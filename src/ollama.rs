use crate::{board::{Board, N, Side}, engine};
use reqwest::{Client, Url};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct Config { pub base: String, pub model: String }
impl Default for Config {
    fn default() -> Self { Self { base: "http://127.0.0.1:11434".into(), model: "qwen2.5:1.5b".into() } }
}
fn endpoint(config: &Config, path: &str) -> Result<Url,String> {
    let mut u = Url::parse(config.base.trim()).map_err(|_| "URL Ollama không hợp lệ".to_string())?;
    if !matches!(u.scheme(), "http"|"https") || u.host_str().is_none() || !u.username().is_empty()
        || u.password().is_some() || u.query().is_some() || u.fragment().is_some() || u.path() != "/" {
        return Err("Chỉ nhập URL gốc http(s)://host:port, không kèm đường dẫn hoặc thông tin đăng nhập.".into());
    }
    u.set_path(path);
    Ok(u)
}
fn client() -> Result<Client,String> {
    Client::builder().connect_timeout(Duration::from_secs(3)).timeout(Duration::from_secs(25))
        .redirect(reqwest::redirect::Policy::none()).no_proxy().build().map_err(|_| "Không tạo được HTTP client".into())
}
async fn read_json(mut response: reqwest::Response) -> Result<Value,String> {
    if !response.status().is_success() { return Err(format!("Ollama HTTP {}", response.status().as_u16())); }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| "Lỗi đọc phản hồi Ollama".to_string())? {
        if bytes.len()+chunk.len() > 128*1024 { return Err("Phản hồi Ollama quá lớn".into()); }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| "Ollama trả về JSON không hợp lệ".into())
}
fn request_error(e:reqwest::Error) -> String {
    if e.is_timeout() { "Ollama quá thời gian chờ".into() }
    else if e.is_connect() { "Không kết nối được Ollama".into() }
    else { "Yêu cầu đến Ollama thất bại".into() }
}
pub async fn test(config: &Config) -> Result<String,String> {
    let url=endpoint(config,"/api/tags")?;
    let response=client()?.get(url).send().await.map_err(request_error)?;
    let v=read_json(response).await?;
    let model=config.model.trim();
    let latest=format!("{model}:latest");
    let found=v.get("models").and_then(Value::as_array).ok_or("Danh sách model không hợp lệ")?.iter().any(|m| {
        let n=m.get("name").and_then(Value::as_str).unwrap_or_default(); n==model || n==latest.as_str()
    });
    if found { Ok(format!("Đã kết nối · {model}")) } else { Err(format!("Kết nối được, nhưng chưa có model {model}")) }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply { row: usize, col: usize }
fn validate(content: &str, board: &Board, allowed: &[usize]) -> Result<usize,String> {
    let m:Reply=serde_json::from_str(content).map_err(|_| "AI không trả đúng JSON row/col".to_string())?;
    if !(1..=N).contains(&m.row) || !(1..=N).contains(&m.col) { return Err("AI chọn tọa độ ngoài bàn cờ".into()); }
    let p=(m.row-1)*N+(m.col-1);
    if !board.empty(p) || !allowed.contains(&p) { return Err("AI chọn nước không hợp lệ hoặc ngoài danh sách".into()); }
    Ok(p)
}
pub async fn choose(config: &Config, board: &Board, side: Side) -> Result<usize,String> {
    let url=endpoint(config,"/api/chat")?;
    let model=config.model.trim();
    if model.is_empty() { return Err("Chưa nhập tên model".into()); }
    let allowed=engine::candidates(board,side,12);
    if allowed.is_empty() { return Err("Không còn nước hợp lệ".into()); }
    let pairs:Vec<_>=allowed.iter().map(|p| format!("({}, {})", p/N+1, p%N+1)).collect();
    let prompt=format!("You play {} in a 15x15 freestyle Gomoku game. Five or more in a row wins. Opponent is {}. Empty cells are dots. Rows and columns start at 1. Choose exactly one move from this list, considering attack, defense and forks: {}. Return ONLY a JSON object with integer row and col.\nBoard:\n{}",side.mark(),side.other().mark(),pairs.join(", "),board.display_grid());
    let payload=json!({
        "model": model, "stream": false,
        "messages": [{"role":"user", "content":prompt}],
        "format": {"type":"object","properties":{"row":{"type":"integer","minimum":1,"maximum":15},"col":{"type":"integer","minimum":1,"maximum":15}},"required":["row","col"],"additionalProperties":false},
        "options":{"temperature":0.1,"num_predict":96,"num_ctx":2048}
    });
    let response=client()?.post(url).json(&payload).send().await.map_err(request_error)?;
    let v=read_json(response).await?;
    let content=v.pointer("/message/content").and_then(Value::as_str).ok_or("Thiếu message.content trong phản hồi")?;
    validate(content,board,&allowed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn rejects_bad_provider_moves() {
        let mut b=Board::default(); b.put(0,Side::X);
        let allowed=[0,16];
        assert_eq!(validate(r#"{"row":2,"col":2}"#,&b,&allowed),Ok(16));
        for reply in [r#"{"row":0,"col":2}"#,r#"{"row":16,"col":2}"#,r#"{"row":1,"col":1}"#,r#"{"row":2,"col":3}"#,r#"{"row":2,"col":2,"extra":0}"#,"not json"] { assert!(validate(reply,&b,&allowed).is_err()); }
    }
    #[test] fn endpoint_is_root_only() {
        assert_eq!(endpoint(&Config::default(),"/api/chat").unwrap().as_str(),"http://127.0.0.1:11434/api/chat");
        for base in ["file:///a","http://user@localhost","http://localhost/api/chat","http://localhost/?key=x"] {
            assert!(endpoint(&Config{base:base.into(),model:"m".into()},"/api/chat").is_err());
        }
    }
}

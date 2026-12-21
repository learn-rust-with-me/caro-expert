use caro_tools::{Result, frame, require};
use serde_json::{Value, json};
use std::{fs::File, path::Path};
pub const STAGES: [&str; 4] = ["timing", "roi3", "roi1", "native"];
pub const VERSIONS: [&str; 2] = ["panel", "refined"];
pub const LOCK: &str = "0546ad58300f46e7097843a1b3a897c748b0c93a135f03cfc19ddb38b85e68e0";
pub const MANIFEST: &str = "cd0ef076810998195c2aade6ad77c8f2f268ae0f";
pub const LOCK_ID: &str = "f63d2ccd5e15fe72a0353f2d6d9ad4a217efd3e8";
pub fn pins() -> Value {
    json!({"panel":{"head":"0c869d6982e7b1ee9b00be672d70053e330dc202","src":"78a2a415a8932876b36450a8f5f2a70f79e29d26","run":"49712661547","artifact":16959304657i64,"archive":"a4d170975b7286925c2bb8230f290f9abb2d777335e5fe0964369218cdd3e45e","binary":"fdb098067025d86ec0e93250409b2573fae9ff9d286ae44dbd21d2777fac651d"},"refined":{"head":"93ee5de03e0a180f9cb7cc96d506bfb7c8111895","src":"68934137c8befce6fb9794687d08c985ab40c21b","run":"49715047883","artifact":16962785064i64,"archive":"3b658cc340b9704135ab9123c7c5746fdc55dd0d7e2389b439b849c976f0a9f8","binary":"7bf2dbc97d6ac583b442cc86365a02023b1021ceb114324a9ce1886cbc911c8b"}})
}
pub struct Archive(pub zip::ZipArchive<File>);
impl Archive {
    pub fn open(path: &Path, digest: &str) -> Result<Self> {
        Ok(Self(frame::zip(path, digest)?))
    }
    pub fn bytes(&mut self, key: &str) -> Result<Vec<u8>> {
        frame::member(&mut self.0, key)
    }
    pub fn string(&mut self, key: &str) -> Result<String> {
        Ok(String::from_utf8(self.bytes(key)?)?)
    }
    pub fn json(&mut self, key: &str) -> Result<Value> {
        Ok(serde_json::from_slice(&self.bytes(key)?)?)
    }
    pub fn original(root: &Path, name: &str) -> Result<Self> {
        let pin = &pins()[name];
        let mut z = Self::open(
            &root.join(format!("{name}.zip")),
            pin["archive"].as_str().unwrap(),
        )?;
        let r = z.json("report.json")?;
        require(
            r["head"] == pin["head"]
                && r["run"] == pin["run"]
                && r["attempt"] == "1"
                && r["performance_proxy"] == "WITHIN_REVIEW_TARGET"
                && pin["head"] == z.string("head.txt")?.trim()
                && z.string("lock-sha256.txt")?.split_whitespace().next() == Some(LOCK)
                && z.string("candidate-sha256.txt")?.split_whitespace().next()
                    == pin["binary"].as_str(),
            "original identity",
        )?;
        Ok(z)
    }
}

//! Read-only x64 System32 import/export comparison. Never loads DLLs.
use caro_tools::{Result, require, sha};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::Path,
};
type Api = BTreeMap<String, BTreeMap<String, String>>;
struct Bytes(Vec<u8>);
impl Bytes {
    fn slice(&self, i: usize, n: usize) -> Result<&[u8]> {
        self.0
            .get(i..i.checked_add(n).ok_or("offset overflow")?)
            .ok_or("truncated PE".into())
    }
    fn word(&self, i: usize) -> Result<usize> {
        Ok(u16::from_le_bytes(self.slice(i, 2)?.try_into()?) as usize)
    }
    fn dword(&self, i: usize) -> Result<usize> {
        Ok(u32::from_le_bytes(self.slice(i, 4)?.try_into()?) as usize)
    }
    fn string(&self, i: usize) -> Result<String> {
        let tail = self.0.get(i..).ok_or("bad string")?;
        let bytes = &tail[..tail
            .iter()
            .position(|&b| b == 0)
            .ok_or("unterminated string")?];
        require(bytes.is_ascii(), "non-ASCII symbol")?;
        Ok(std::str::from_utf8(bytes)?.into())
    }
    fn wide(&self, i: usize, len: usize) -> Result<String> {
        require(len.is_multiple_of(2), "invalid UTF16 length")?;
        Ok(String::from_utf16(
            &self
                .slice(i, len)?
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect::<Vec<_>>(),
        )?
        .to_lowercase())
    }
}
struct Pe {
    b: Bytes,
    opt: usize,
    sections: Vec<usize>,
}
impl Pe {
    fn open(dir: &Path, name: &str) -> Result<Self> {
        require(
            name.len() > 4
                && name.ends_with(".dll")
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b)),
            "invalid DLL name",
        )?;
        let b = Bytes(fs::read(dir.join(name))?);
        let base = b.dword(60)?;
        let opt = base + 24;
        require(
            b.slice(base, 4)? == b"PE\0\0" && b.word(base + 4)? == 0x8664 && b.word(opt)? == 523,
            "expected x64 PE32+",
        )?;
        let pos = opt + b.word(base + 20)?;
        let sections = (0..b.word(base + 6)?).map(|i| pos + i * 40).collect();
        Ok(Self { b, opt, sections })
    }
    fn ptr(&self, rva: usize) -> Result<usize> {
        for &s in &self.sections {
            let addr = self.b.dword(s + 12)?;
            if (addr..addr + self.b.dword(s + 16)?).contains(&rva) {
                return Ok(rva - addr + self.b.dword(s + 20)?);
            }
        }
        Err(format!("unmapped RVA {rva}").into())
    }
    fn contracts(&self) -> Result<Api> {
        let mut found = None;
        for &s in &self.sections {
            if self.b.slice(s, 8)? == b".apiset\0" {
                require(found.is_none(), "duplicate API set")?;
                found = Some(self.b.dword(s + 20)?);
            }
        }
        let start = found.ok_or("missing API set")?;
        require(self.b.dword(start)? == 6, "unsupported API set format")?;
        let b = Bytes(self.b.slice(start, self.b.dword(start + 4)?)?.to_vec());
        let mut api = Api::new();
        for i in 0..b.dword(12)? {
            let p = b.dword(16)? + 24 * i;
            let key = b.wide(b.dword(p + 4)?, b.dword(p + 12)?)?;
            let mut map = BTreeMap::new();
            for j in 0..b.dword(p + 20)? {
                let q = b.dword(p + 16)? + 20 * j;
                map.insert(
                    b.wide(b.dword(q + 4)?, b.dword(q + 8)?)?,
                    b.wide(b.dword(q + 12)?, b.dword(q + 16)?)?,
                );
            }
            api.insert(key, map);
        }
        Ok(api)
    }
    fn symbols(&self) -> Result<Symbols> {
        let mut funcs = BTreeMap::new();
        let mut deps = vec![];
        let b = &self.b;
        let ex = b.dword(self.opt + 112)?;
        let length = b.dword(self.opt + 116)?;
        let imp = b.dword(self.opt + 120)?;
        if ex != 0 {
            let p = self.ptr(ex)? + 16;
            let first = b.dword(p)?;
            let table = self.ptr(b.dword(p + 12)?)?;
            for i in 0..b.dword(p + 4)? {
                let rva = b.dword(table + 4 * i)?;
                if rva != 0 {
                    let forward = if (ex..ex + length).contains(&rva) {
                        b.string(self.ptr(rva)?)?
                    } else {
                        String::new()
                    };
                    funcs.insert(format!("#{}", first + i), forward);
                }
            }
            for i in 0..b.dword(p + 8)? {
                let id = b.dword(self.ptr(b.dword(p + 16)?)? + 4 * i)?;
                let ord = first + b.word(self.ptr(b.dword(p + 20)?)? + 2 * i)?;
                let value = funcs
                    .get(&format!("#{ord}"))
                    .ok_or("missing ordinal")?
                    .clone();
                funcs.insert(b.string(self.ptr(id)?)?, value);
            }
        }
        if imp != 0 {
            let mut p = self.ptr(imp)?;
            while b.dword(p + 12)? != 0 {
                let dll = b.string(self.ptr(b.dword(p + 12)?)?)?.to_ascii_lowercase();
                let thunk = b.dword(p)?;
                let mut q = self.ptr(if thunk == 0 { b.dword(p + 16)? } else { thunk })?;
                loop {
                    let v = u64::from_le_bytes(b.slice(q, 8)?.try_into()?);
                    if v == 0 {
                        break;
                    }
                    let key = if v >> 63 != 0 {
                        format!("#{}", v & 65535)
                    } else {
                        b.string(self.ptr(usize::try_from(v)?)? + 2)?
                    };
                    deps.push((dll.clone(), key));
                    q += 8;
                }
                p += 20;
            }
        }
        Ok(Symbols { funcs, deps })
    }
}
struct Symbols {
    funcs: BTreeMap<String, String>,
    deps: Vec<(String, String)>,
}
fn resolve(api: &Api, lib: &str, parent: &str) -> Option<String> {
    let mut dll = lib.to_ascii_lowercase();
    if !dll.ends_with(".dll") {
        dll.push_str(".dll")
    }
    if !dll.starts_with("api-") && !dll.starts_with("ext-") {
        return Some(dll);
    }
    let map = api.get(dll.strip_suffix(".dll")?.rsplit_once('-')?.0)?;
    map.get(parent).or_else(|| map.get("")).cloned()
}
fn main() -> Result<()> {
    let dir = Path::new(&env::var_os("SystemRoot").ok_or("SystemRoot required")?).join("System32");
    let api = Pe::open(&dir, "apisetschema.dll")?.contracts()?;
    let native: Value = serde_json::from_slice(&fs::read(
        env::args_os().nth(1).ok_or("expected native.json")?,
    )?)?;
    let mut stack = vec![];
    let mut hosts = BTreeMap::new();
    const APP: &str = "caro-iced.exe";
    for (name, rows) in native["pe_imports"].as_object().ok_or("missing imports")? {
        let lib = name.to_ascii_lowercase();
        for row in rows.as_array().ok_or("bad imports")? {
            let row = row.as_str().ok_or("bad symbol")?;
            if row.starts_with("vma:") {
                continue;
            }
            if lib.starts_with("api-") {
                hosts.insert(lib.clone(), resolve(&api, &lib, APP));
            }
            stack.push((
                APP.to_owned(),
                lib.clone(),
                row.split_whitespace()
                    .last()
                    .ok_or("missing symbol")?
                    .to_owned(),
            ));
        }
    }
    let mut seen = BTreeSet::new();
    let mut failed = BTreeSet::new();
    let mut direct = BTreeSet::new();
    let mut providers = BTreeMap::new();
    let mut cache = BTreeMap::new();
    let mut forwards = 0;
    while let Some(request) = stack.pop() {
        if !seen.insert(request.clone()) {
            continue;
        }
        let (parent, lib, key) = &request;
        let Some(dll) = resolve(&api, lib, parent)
            .filter(|n| !n.is_empty() && !n.contains(['/', '\\', ':']) && dir.join(n).is_file())
        else {
            failed.insert(request);
            continue;
        };
        if !cache.contains_key(&dll) {
            let pe = Pe::open(&dir, &dll)?;
            providers.insert(dll.clone(), sha(&pe.b.0));
            let Symbols { funcs, deps } = pe.symbols()?;
            stack.extend(deps.into_iter().map(|(d, k)| (dll.clone(), d, k)));
            cache.insert(dll.clone(), funcs);
        }
        let Some(forward) = cache[&dll].get(key) else {
            failed.insert(request);
            continue;
        };
        if !forward.is_empty() {
            let (d, k) = forward.rsplit_once('.').ok_or("invalid forwarder")?;
            stack.push((dll, d.to_ascii_lowercase(), k.to_owned()));
            forwards += 1;
        }
        if parent == APP {
            direct.insert((lib.clone(), key.clone()));
        }
    }
    let result = json!({"requests":seen.len(),"direct":direct.len(),"forwarders":forwards,"unresolved_count":failed.len(),"unresolved":failed.iter().take(30).collect::<Vec<_>>(),"api_hosts":hosts,"system32_files":providers.len(),"sha256":providers});
    println!("{result:#}");
    Ok(())
}
#[test]
fn resolution() {
    let api = Api::from([(
        "api-test".into(),
        BTreeMap::from([
            ("".into(), "default.dll".into()),
            ("a.dll".into(), "alias.dll".into()),
        ]),
    )]);
    assert_eq!(
        resolve(&api, "api-test-0", "a.dll").as_deref(),
        Some("alias.dll")
    );
    assert_eq!(
        resolve(&api, "API-TEST-0.DLL", "b.dll").as_deref(),
        Some("default.dll")
    );
    assert_eq!(
        resolve(&api, "KERNEL32", "").as_deref(),
        Some("kernel32.dll")
    );
    assert!(resolve(&api, "ext-unknown-0.dll", "").is_none());
    assert!(Bytes(vec![0; 2]).dword(0).is_err());
}

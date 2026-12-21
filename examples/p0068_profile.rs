//! Diagnostic-only baseline driver for P006.8. No production engine edits.
//! Corpus and direct-window oracle derived from frozen P006.6 replay (7d10683).
#![allow(dead_code)]
#[path = "../crates/caro-expert-core/src/board.rs"]
mod board;
mod traced {
    include!("support/engine_p0064.rs");
    include!("support/fixed_depth.inc.rs");
}
use board::{Board, Side, Outcome, AREA, N, DIRS, index};
use std::{collections::BTreeSet, sync::{OnceLock, atomic::AtomicBool}, time::{Duration, Instant}, io::{self, BufRead, Write}};

const TRACES: [(&str,usize,&str);16] = [
    ("p000", 0, include_str!("../docs/evidence/p0065-403b06b/games-p000-0.csv")),
    ("p000", 1, include_str!("../docs/evidence/p0065-403b06b/games-p000-1.csv")),
    ("p000", 2, include_str!("../docs/evidence/p0065-403b06b/games-p000-2.csv")),
    ("p000", 3, include_str!("../docs/evidence/p0065-403b06b/games-p000-3.csv")),
    ("p000", 4, include_str!("../docs/evidence/p0065-403b06b/games-p000-4.csv")),
    ("p000", 5, include_str!("../docs/evidence/p0065-403b06b/games-p000-5.csv")),
    ("p000", 6, include_str!("../docs/evidence/p0065-403b06b/games-p000-6.csv")),
    ("p000", 7, include_str!("../docs/evidence/p0065-403b06b/games-p000-7.csv")),
    ("p0063", 0, include_str!("../docs/evidence/p0065-403b06b/games-p0063-0.csv")),
    ("p0063", 1, include_str!("../docs/evidence/p0065-403b06b/games-p0063-1.csv")),
    ("p0063", 2, include_str!("../docs/evidence/p0065-403b06b/games-p0063-2.csv")),
    ("p0063", 3, include_str!("../docs/evidence/p0065-403b06b/games-p0063-3.csv")),
    ("p0063", 4, include_str!("../docs/evidence/p0065-403b06b/games-p0063-4.csv")),
    ("p0063", 5, include_str!("../docs/evidence/p0065-403b06b/games-p0063-5.csv")),
    ("p0063", 6, include_str!("../docs/evidence/p0065-403b06b/games-p0063-6.csv")),
    ("p0063", 7, include_str!("../docs/evidence/p0065-403b06b/games-p0063-7.csv")),
];
const CORPUS: &str = "403b06b904246d12cc046985e1b823a7b363964d";
const SOURCE: &str = "ac6feb398c1d3580d5f0801d4ef320e15ba10caf";
const SHARDS: usize = 8;
struct Case { opponent: &'static str, pair:usize, side:Side, ply:usize, played:usize, b:Board,
    recorded_us:u128, recorded_depth:u8, recorded_kind:String }
fn corpus()->Vec<Case>{
    let mut cases=Vec::new(); let mut games=BTreeSet::new(); let mut losses=0;
    for (opp,shard,text) in TRACES {
        let mut lines=text.lines(); let meta=lines.next().expect("metadata");
        assert!(meta.contains(&format!("head={CORPUS}"))&&meta.contains(&format!("candidate={SOURCE}"))&&
                meta.contains(&format!("opponent={opp},"))&&meta.contains(&format!("shard={shard},"))&&
                meta.contains("budget_ms=1700,max_plies=225,mode=single"));
        assert_eq!(lines.next().unwrap(),"pair,candidate_side,result,plies,opening_len,game_wall_us,moves,wall_us,engine_ms,depth,nodes,qnodes,tactical_nodes,proof,kind");
        let mut rows=0;
        for line in lines{
            let f:Vec<_>=line.split(',').collect(); assert_eq!(f.len(),15);
            let pair:usize=f[0].parse().unwrap(); assert!((shard*5+1..=shard*5+5).contains(&pair));
            let candidate=match f[1]{"X"=>Side::X,"O"=>Side::O,_=>panic!("color")};
            assert!(games.insert((opp,pair,f[1])));rows+=1;
            let moves:Vec<usize>=f[6].split(';').map(|x|x.parse().unwrap()).collect();
            let opening:usize=f[4].parse().unwrap();
            assert_eq!(moves.len(),f[3].parse::<usize>().unwrap()); assert!((4..=9).contains(&opening));
            let us:Vec<_>=f[7].split(';').collect();let depths:Vec<_>=f[9].split(';').collect();
            let kinds:Vec<_>=f[14].split(';').collect();
            assert_eq!(us.len(),moves.len()-opening);assert_eq!(us.len(),depths.len());assert_eq!(us.len(),kinds.len());
            let mut b=Board::default(); let mut side=Side::X;let mut outcome=Outcome::Playing;
            for (i,&q) in moves.iter().enumerate(){
                assert_eq!(outcome,Outcome::Playing,"move after terminal"); assert!(b.empty(q),"illegal historical move");
                if f[2]=="loss"&&i>=opening&&side==candidate {
                    let j=i-opening;
                    cases.push(Case{opponent:opp,pair,side,ply:i+1,played:q,b:b.clone(),
                        recorded_us:us[j].parse().unwrap(),recorded_depth:depths[j].parse().unwrap(),recorded_kind:kinds[j].to_string()});
                }
                assert!(b.put(q,side));outcome=b.outcome(q,side);side=side.other();
            }
            let actual=match outcome{Outcome::Won(s) if s==candidate=>"win",Outcome::Won(_)=>"loss",
                Outcome::Draw=>"draw",Outcome::Playing=>"cap"};
            assert_eq!(actual,f[2]);assert_ne!(actual,"cap");losses+=(actual=="loss") as usize;
        }
        assert_eq!(rows,10);
    }
    assert_eq!(games.len(),160);assert_eq!(losses,72);assert_eq!(cases.len(),1353);
    assert_eq!(cases.iter().filter(|c|c.opponent=="p000").count(),665);
    assert_eq!(cases.iter().filter(|c|c.opponent=="p0063").count(),688);
    cases
}
fn windows()->&'static Vec<[usize;5]>{
    static W:OnceLock<Vec<[usize;5]>>=OnceLock::new();
    W.get_or_init(||{
        let mut out=Vec::new();
        for p in 0..AREA{let (r,c)=((p/N) as isize,(p%N) as isize);
            for (dr,dc) in DIRS{if index(r+4*dr,c+4*dc).is_some(){
                out.push(std::array::from_fn(|k|index(r+k as isize*dr,c+k as isize*dc).unwrap()));
            }}
        }out
    })
}
// Independent direct window implementation; does not use packed engine caches.
fn holes(b:&Board,s:Side)->Vec<usize>{
    let mut found=[false;AREA];
    for w in windows(){
        let mut own=0;let mut empty=None;let mut blocked=false;
        for &q in w{match b.at(q){Some(x) if x==s=>own+=1,None=>empty=Some(q),_=>{blocked=true;break;}}}
        if !blocked&&own==4{found[empty.expect("hole")]=true;}
    }
    (0..AREA).filter(|&q|found[q]).collect()
}

// Exhaustive exact immediate/fork oracle for a nonterminal attacker-to-move
// board. A three-ply win means a legal move creates two distinct winning holes
// with no opponent immediate win. No engine ordering/threat tables used.
fn win3(b:&Board,s:Side)->bool{
    if !holes(b,s).is_empty(){return true;}
    let opp=holes(b,s.other());
    if opp.len()>=2||b.full(){return false;}
    let mut first=[None;AREA];
    for w in windows(){
        let mut own=0;let mut empty=[0;2];let mut n=0;let mut blocked=false;
        for &q in w {match b.at(q){
            Some(x) if x==s=>own+=1,None=>{if n<2{empty[n]=q;}n+=1;},
            _=>{blocked=true;break;}
        }}
        if blocked||own!=3||n!=2{continue;}
        for (q,h) in [(empty[0],empty[1]),(empty[1],empty[0])] {
            if !opp.is_empty()&&q!=opp[0]{continue;}
            if first[q].is_some_and(|old|old!=h){return true;}
            first[q]=Some(h);
        }
    }
    false
}
// Verify a particular positive proof of length 1, 3 or 5. For a non-forcing
// first move at length five, check EVERY legal defender reply, including
// remote counter-fours. Longer positive proofs are explicitly unverified.
fn short_proof(b:&Board,s:Side,q:usize,plies:u8)->bool{
    if !b.empty(q)||!matches!(plies,1|3|5){return false;}
    let mut p=b.clone();assert!(p.put(q,s));
    match p.outcome(q,s){Outcome::Won(_)=>return true,Outcome::Draw=>return false,Outcome::Playing=>{}}
    if plies==1||!holes(&p,s.other()).is_empty(){return false;}
    let own=holes(&p,s);
    if own.len()>=2{return true;}
    if plies==3{return false;}
    if let Some(&block)=own.first(){
        assert!(p.put(block,s.other()));
        return p.outcome(block,s.other())==Outcome::Playing&&win3(&p,s);
    }
    for reply in 0..AREA {
        if !p.empty(reply){continue;}
        assert!(p.put(reply,s.other()));
        let ok=p.outcome(reply,s.other())==Outcome::Playing&&win3(&p,s);
        p.remove(reply);if !ok{return false;}
    }
    true
}
fn mandatory(b:&Board,s:Side,q:usize){
    assert!(b.empty(q));
    let own=holes(b,s);let opp=holes(b,s.other());
    if !own.is_empty(){assert!(own.contains(&q),"missed immediate win");}
    else if opp.len()==1{assert_eq!(q,opp[0],"missed unique mandatory block");}
}

// A bounded danger is exact only for the next opponent turn (win in <=3 plies).
// A move not flagged here is NOT certified strategically safe.
fn after_win3(b:&Board,s:Side,q:usize)->bool{
    let mut p=b.clone();assert!(p.put(q,s));
    p.outcome(q,s)==Outcome::Playing && win3(&p,s.other())
}
fn bounded_escape_count(b:&Board,s:Side)->usize{
    (0..AREA).filter(|&q|b.empty(q)&&!after_win3(b,s,q)).count()
}

fn eligible(c: &Case) -> bool {
    holes(&c.b, c.side).is_empty() && holes(&c.b, c.side.other()).is_empty()
}
fn warm(cases: &[Case]) {
    assert_eq!(traced::BUDGET_MS, 1700);
    assert_eq!(traced::MAX_DEPTH, 12);
    assert_eq!(traced::TACTICAL_MAX_PLY, 24);
    let _ = traced::candidates(&cases[0].b, cases[0].side, 16);
}
// Linux perf --clockid mono uses the same clock domain as CLOCK_MONOTONIC.
// This code is diagnostic only; the normal smoke protocol is unchanged.
#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
fn clock_ns(id: std::ffi::c_int) -> u128 {
    #[repr(C)]
    struct Timespec { sec: i64, nsec: i64 }
    unsafe extern "C" { fn clock_gettime(id: std::ffi::c_int, ts: *mut Timespec) -> std::ffi::c_int; }
    let mut ts = Timespec { sec: 0, nsec: 0 };
    // SAFETY: Linux 64-bit timespec layout; valid writable object.
    assert_eq!(unsafe { clock_gettime(id, &mut ts) }, 0);
    assert!(ts.sec >= 0 && (0..1_000_000_000).contains(&ts.nsec));
    ts.sec as u128 * 1_000_000_000 + ts.nsec as u128
}
#[cfg(not(all(target_os = "linux", target_pointer_width = "64")))]
fn clock_ns(_: std::ffi::c_int) -> u128 { panic!("profiling requires 64-bit Linux") }

struct Clock { wall: Instant, mono: u128, cpu: u128, enabled: bool }
impl Clock {
    fn start(enabled: bool) -> Self {
        let mono = if enabled { clock_ns(1) } else { 0 };
        let cpu = if enabled { clock_ns(2) } else { 0 };
        Self { wall: Instant::now(), mono, cpu, enabled }
    }
    fn finish(self) -> (u128, String) {
        let wall = self.wall.elapsed().as_nanos().max(1);
        if !self.enabled { return (wall, String::new()); }
        let cpu = clock_ns(2).checked_sub(self.cpu).expect("process CPU monotonic");
        let end = clock_ns(1);
        assert!(end > self.mono && cpu > 0);
        (wall, format!(",{cpu},{},{end}", self.mono))
    }
}
fn measure(cases: &[Case], mode: &str, id: usize) -> String {
    measure_clocked(cases, mode, id, false)
}
fn measure_clocked(cases: &[Case], mode: &str, id: usize, clocks: bool) -> String {
    let c = &cases[id];
    traced::clear_order_cache();
    match mode {
        "fixed" => {
            assert!(eligible(c), "fixed case has immediate holes");
            let start = Clock::start(clocks);
            let (score, pos, nodes, qnodes) = traced::fixed_depth(&c.b, c.side, 4);
            let (ns, extra) = start.finish();
            mandatory(&c.b, c.side, pos);
            format!("{id},fixed,{score},{pos},{nodes},{qnodes},{ns}{extra}")
        }
        "full" => {
            let cancel = AtomicBool::new(false);
            let start = Clock::start(clocks);
            let r = traced::best_move_with_budget(&c.b, c.side, &cancel, Duration::from_millis(1700)).expect("full move");
            let (ns, extra) = start.finish();
            mandatory(&c.b, c.side, r.pos);
            let danger = after_win3(&c.b, c.side, r.pos);
            let escape = if danger { bounded_escape_count(&c.b, c.side).to_string() } else { "-".into() };
            let proof = r.proven_plies.map_or("-".into(), |p| p.to_string());
            if let Some(p) = r.proven_plies {
                if p <= 5 { assert!(short_proof(&c.b, c.side, r.pos, p), "false short proof"); }
            }
            format!("{id},full,{},{},{},{},{},{},{},{},{},{}{extra}", r.pos, r.kind.label(), r.depth, proof,
                r.nodes, r.qnodes, r.tactical_nodes, ns, danger as u8, escape)
        }
        _ => panic!("expected fixed or full"),
    }
}
fn main() {
    let cases = corpus();
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--list") => {
            assert!(args.next().is_none());
            println!("case,eligible");
            for (i, c) in cases.iter().enumerate() { println!("{i},{}", eligible(c) as u8); }
        }
        Some(mode @ ("--serve" | "--serve-profile")) => {
            let clocks = mode == "--serve-profile";
            assert!(args.next().is_none());
            warm(&cases);
            println!("ready");
            io::stdout().flush().unwrap();
            for line in io::stdin().lock().lines() {
                let line = line.unwrap();
                if line == "quit" { break; }
                let mut fields = line.split_whitespace();
                let mode = fields.next().expect("mode");
                let id: usize = fields.next().expect("case").parse().unwrap();
                assert!(fields.next().is_none());
                println!("{}", measure_clocked(&cases, mode, id, clocks));
                io::stdout().flush().unwrap();
            }
        }
        _ => panic!("usage: --list | --serve | --serve-profile"),
    }
}
#[cfg(test)]
mod profile_driver_tests {
    use super::*;
    #[test]
    fn frozen_corpus_and_eligibility() {
        let cases = corpus();
        assert_eq!(cases.len(), 1353);
        assert_eq!(cases.iter().filter(|c| eligible(c)).count(), 1022);
        for c in &cases { mandatory(&c.b, c.side, c.played); }
        for shard in 0..SHARDS {
            assert!(cases.iter().enumerate().any(|(i,c)| i % SHARDS == shard && eligible(c)));
        }
    }
    #[test]
    fn fixed_work_repeat_has_identical_tuple() {
        let cases = corpus();
        warm(&cases);
        let id = cases.iter().position(eligible).unwrap();
        let a = measure(&cases, "fixed", id);
        let b = measure(&cases, "fixed", id);
        assert_eq!(a.rsplit_once(',').unwrap().0, b.rsplit_once(',').unwrap().0);
    }
}

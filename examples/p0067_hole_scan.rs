//! P006.7: capped distinct winning-hole A/B on the entire frozen P006.5 loss corpus.
//! Performance experiment only; no strength claim or search policy change.
#![allow(dead_code)]
#[allow(dead_code)]
#[path="../crates/caro-expert-core/src/board.rs"]
mod board;
#[allow(dead_code)]
mod traced {
    include!("support/engine_p0067.rs");
    #[cfg(not(test))]
    include!("support/fixed_depth.inc.rs");
    fn hole_code(p:&Position<'_>,side:Side)->usize {
        match p.winning_hole_class(side) {
            WinningHoleClass::None=>AREA,
            WinningHoleClass::Single(q)=>q,
            WinningHoleClass::Multiple=>AREA+1,
        }
    }
    pub(super) fn audit_holes(b:&Board,side:Side) {
        let p=Position::new(b,geometry());
        let holes=super::holes(b,side);
        let expected=match holes.as_slice(){[]=>AREA,[q]=>*q,_=>AREA+1};
        assert_eq!(hole_code(&p,side),expected);
    }
    #[cfg(not(test))]
    pub(super) fn micro(b:&Board,side:Side)->(usize,u128) {
        let p=Position::new(b,geometry());
        let code=hole_code(&p,side);
        let t=Instant::now();
        for _ in 0..2048 {
            std::hint::black_box(hole_code(std::hint::black_box(&p),std::hint::black_box(side)));
        }
        (code,t.elapsed().as_nanos().max(1))
    }

    // Original generate-then-retain implementation as a deterministic oracle.
    pub(super) fn audit_qscan(b:&Board,side:Side)->u8 {
        let p=Position::new(b,geometry());
        let mut moves=Vec::new();let mut builders=Vec::new();let mut own_fork=false;
        for q in 0..AREA{
            if !p.b.empty(q)||p.nearby[q]==0{continue;}
            let t=p.threats(q);let a=t[side_idx(side)];let d=t[side_idx(side.other())];
            if a.fours>=2{own_fork=true;break;}
            if d.fours>=2{builders.push(q);}
            moves.push(p.rank(q,a,d));
        }
        let new=p.q_candidates(side);
        if own_fork{assert!(new.is_none());return 2;}
        if let Some(&first)=builders.first(){moves.retain(|m|m.forcing||affects_builder(m.p,first));}
        else{moves.retain(|m|m.forcing);}
        let (mut actual,actual_builders)=new.expect("lost candidate scan");
        assert_eq!(actual_builders,builders);
        // Compare full rank/forcing/critical metadata and candidate membership,
        // using the same deterministic order as the production search.
        let cancel=AtomicBool::new(false);
        let search=Search{deadline:Instant::now()+Duration::from_secs(5),cancel:&cancel,nodes:0,qnodes:0,
            tt:Vec::new(),killers:[[None;2];MAX_SEARCH_PLY],history:[[0;AREA];2],countermoves:[[None;AREA];2]};
        search.order(&mut moves,side,0,None,None);
        search.order(&mut actual,side,0,None,None);
        assert_eq!(actual,moves);
        assert_eq!(&p.b,b);assert!(p.history.is_empty());
        (!builders.is_empty()) as u8
    }

    // Audit packed threats against independent coordinate windows and verify
    // mandatory mate/block semantics at the quiescence horizon.
    pub(super) fn audit(b:&Board,side:Side)->bool {
        let mut p=Position::new(b,geometry());
        let own=super::holes(b,side);
        let opp=super::holes(b,side.other());
        assert_eq!(p.winning_moves(side),own);
        assert_eq!(p.winning_moves(side.other()),opp);
        let root=p.ordered(side,ROOT_WIDTH,None);
        if !own.is_empty(){assert_eq!(root.iter().map(|m|m.p).collect::<Vec<_>>(),own);}
        else if !opp.is_empty(){assert_eq!(root.iter().map(|m|m.p).collect::<Vec<_>>(),opp);}
        else {
            for q in 0..AREA {
                if !b.empty(q){continue;}
                let t=p.threats(q);
                for s in [Side::X,Side::O]{
                    let (fours,threes)=super::classes(b,q,s);
                    let a=t[side_idx(s)];
                    assert_eq!((a.fours,a.threes,a.win),(fours,threes,false),"pattern mismatch {q} {s:?}");
                    if fours>0||threes>=2 {assert!(root.iter().any(|m|m.p==q),"critical move excluded {q} {s:?}");}
                }
            }
        }
        let checked=!own.is_empty()||opp.len()>=2;
        if checked {
            let cancel=AtomicBool::new(false);
            let mut s=Search{deadline:Instant::now()+Duration::from_secs(5),cancel:&cancel,nodes:0,qnodes:0,
                tt:vec![None;TT_SIZE],killers:[[None;2];MAX_SEARCH_PLY],history:[[0;AREA];2],countermoves:[[None;AREA];2]};
            let expected=if !own.is_empty(){WIN-1}else{-WIN+2};
            assert_eq!(s.quiescence(&mut p,side,0,0,-INF,INF),Some(expected));
        }
        assert_eq!(&p.b,b);assert!(p.history.is_empty());
        checked
    }
}
#[cfg(not(test))]
#[allow(dead_code)]
mod frozen {
    include!("support/engine_p0064.rs");
    include!("support/fixed_depth.inc.rs");
    fn hole_code(p:&Position<'_>,side:Side)->usize {
        match p.winning_moves(side).as_slice(){[]=>AREA,[q]=>*q,_=>AREA+1}
    }
    pub(super) fn micro(b:&Board,side:Side)->(usize,u128) {
        let p=Position::new(b,geometry());
        let code=hole_code(&p,side);
        let t=Instant::now();
        for _ in 0..2048 {
            std::hint::black_box(hole_code(std::hint::black_box(&p),std::hint::black_box(side)));
        }
        (code,t.elapsed().as_nanos().max(1))
    }
}
use board::{Board,Side,Outcome,AREA,N,DIRS,index};
use std::collections::BTreeSet;
use std::sync::OnceLock;
#[cfg(not(test))]
use std::{sync::atomic::AtomicBool,time::{Duration,Instant},io::{self,Write}};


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
fn classes(b:&Board,q:usize,s:Side)->(i32,i32){
    let (r,c)=((q/N) as isize,(q%N) as isize);
    let mut fours=0;let mut threes=0;
    for (dr,dc) in DIRS{
        let cell=|k:isize|index(r+k*dr,c+k*dc).map(|p|if p==q{s as u8}else{b.at(p).map_or(0,|x|x as u8)});
        let mut holes=BTreeSet::new();
        for start in -4..=0 {
            let vals:Vec<_>=(start..start+5).map(cell).collect();
            if vals.iter().filter(|&&x|x==Some(s as u8)).count()==4&&vals.contains(&Some(0)){
                let k=start+vals.iter().position(|&x|x==Some(0)).unwrap() as isize;
                holes.insert(k);
            }
        }
        fours+=holes.len() as i32;
        let three=(-5..=0).any(|start|{
            let vals:Vec<_>=(start..start+6).map(cell).collect();
            vals[0]==Some(0)&&vals[5]==Some(0)&&vals[1..5].contains(&Some(0))&&
                vals[1..5].iter().filter(|&&x|x==Some(s as u8)).count()==3
        });
        threes+=three as i32;
    }
    (fours,threes)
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
#[cfg(not(test))]
fn probe_text(p:Option<&traced::ProbeTelemetry>)->String{
    p.map_or("-".into(),|p|format!("{}:{}:{}:{}:{}",p.elapsed_us,p.nodes,p.stop,
        p.proof_pos.map_or("-".into(),|x|x.to_string()),p.proof_plies.map_or("-".into(),|x|x.to_string())))
}
#[cfg(not(test))]
fn join(v:&[usize])->String{v.iter().map(ToString::to_string).collect::<Vec<_>>().join(";")}
#[cfg(not(test))]
fn audit_trace(c:&Case,t:&traced::TurnTelemetry,res:&traced::SearchResult)->(usize,usize){
    let mut verified=0;let mut longer=0;
    let mut check=|b:&Board,s:Side,p:&traced::ProbeTelemetry|{
        if let Some(plies)=p.proof_plies{
            let q=p.proof_pos.expect("proof move");
            assert!(b.empty(q));assert!(plies%2==1&&plies<=24);
            assert_eq!(p.stop,"proof");
            if plies<=5{assert!(short_proof(b,s,q,plies),"false short proof pair={} ply={} move={} bound={}",c.pair,c.ply,q,plies);verified+=1;}else{longer+=1;}
        }else{assert!(p.proof_pos.is_none());assert_ne!(p.stop,"proof");}
    };
    for p in [&t.vcf,&t.vct].into_iter().flatten(){check(&c.b,c.side,p);}
    let mut proven=BTreeSet::new();let mut nodes=0;
    for (i,(q,p)) in t.defense.iter().enumerate(){
        assert_eq!(*q,t.root_before[i]);let mut b=c.b.clone();assert!(b.put(*q,c.side));
        check(&b,c.side.other(),p);nodes+=p.nodes;
        if p.proof_plies.is_some(){proven.insert(*q);}
    }
    for p in [&t.vcf,&t.vct].into_iter().flatten(){nodes+=p.nodes;}
    assert_eq!(res.tactical_nodes,nodes);assert!(res.qnodes<=res.nodes);
    if res.kind==traced::SearchKind::Strategic {
        let expected=if proven.len()==t.root_before.len(){t.root_before.clone()}
            else{t.root_before.iter().copied().filter(|q|!proven.contains(q)).collect()};
        assert_eq!(t.root_after,expected);assert!(t.root_after.contains(&res.pos));
        assert!(res.depth<=t.attempted_depth&&t.attempted_depth<=12);
        assert_eq!(t.last_score.is_some(),res.depth>0);
    }else{
        assert!(t.root_after.is_empty()&&t.defense.is_empty());
        if res.kind==traced::SearchKind::Immediate{
            assert!(t.root_before.is_empty());
            if let Some(n)=res.proven_plies{assert_eq!(n,1);assert!(short_proof(&c.b,c.side,res.pos,1));verified+=1;}
        }else{
            let p=if res.kind==traced::SearchKind::Vcf{t.vcf.as_ref()}else{t.vct.as_ref()}.unwrap();
            assert_eq!(p.proof_pos,Some(res.pos));assert_eq!(p.proof_plies,res.proven_plies);
        }
    }
    (verified,longer)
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

#[cfg(not(test))]
fn main(){
    let mut args=std::env::args().skip(1);let shard:usize=args.next().expect("shard 0..7").parse().unwrap();
    assert!(shard<SHARDS&&args.next().is_none());
    let cases=corpus();let warm=&cases[0];
    let _=traced::candidates(&warm.b,warm.side,16);
    let _=frozen::candidates(&warm.b,warm.side,16);
    assert_eq!(traced::BUDGET_MS,1700);assert_eq!(frozen::BUDGET_MS,1700);
    assert_eq!(traced::MAX_DEPTH,12);assert_eq!(traced::TACTICAL_MAX_PLY,24);
    let sha=std::env::var("GITHUB_SHA").expect("exact head required");
    println!("meta,head={sha},corpus={CORPUS},baseline={SOURCE},shard={shard},budget_ms=1700,mode=single,fixed_depth=4,fixed_repeats=3,micro_repeats=2048");
    println!("case,opponent,pair,side,ply,played,order,old_move,new_move,old_us,new_us,old_kind,new_kind,old_depth,new_depth,old_proof,new_proof,old_nodes,new_nodes,old_qnodes,new_qnodes,old_tactical,new_tactical,old_danger,new_danger,escape_count,old_fixed,new_fixed,x_code,x_old_ns,x_new_ns,o_code,o_old_ns,o_new_ns");
    for (i,c) in cases.iter().enumerate().filter(|(i,_)|i%SHARDS==shard){
        let ab=(i/SHARDS)%2==0;
        for side in [Side::X,Side::O]{traced::audit_holes(&c.b,side);}
        let (ox,nx)=if ab{let a=frozen::micro(&c.b,Side::X);let b=traced::micro(&c.b,Side::X);(a,b)}
            else{let b=traced::micro(&c.b,Side::X);let a=frozen::micro(&c.b,Side::X);(a,b)};
        let (oo,no)=if !ab{let a=frozen::micro(&c.b,Side::O);let b=traced::micro(&c.b,Side::O);(a,b)}
            else{let b=traced::micro(&c.b,Side::O);let a=frozen::micro(&c.b,Side::O);(a,b)};
        assert_eq!(ox.0,nx.0);assert_eq!(oo.0,no.0);
        let cancel=AtomicBool::new(false);let budget=Duration::from_millis(1700);
        let old=||{frozen::clear_order_cache();let t=Instant::now();
            let r=frozen::best_move_with_budget(&c.b,c.side,&cancel,budget).expect("old move");(r,t.elapsed().as_micros())};
        let new=||{traced::clear_order_cache();let t=Instant::now();
            let r=traced::best_move_with_budget(&c.b,c.side,&cancel,budget).expect("new move");(r,t.elapsed().as_micros())};
        let ((a,au),(b,bu))=if ab{let x=old();let y=new();(x,y)}else{let y=new();let x=old();(x,y)};
        mandatory(&c.b,c.side,a.pos);mandatory(&c.b,c.side,b.pos);
        let ad=after_win3(&c.b,c.side,a.pos);let bd=after_win3(&c.b,c.side,b.pos);
        let escape=if ad||bd{bounded_escape_count(&c.b,c.side).to_string()}else{"-".into()};
        let mut af=Vec::new();let mut bf=Vec::new();let mut first=None;
        if holes(&c.b,c.side).is_empty()&&holes(&c.b,c.side.other()).is_empty(){
            let old=||{let t=Instant::now();let x=frozen::fixed_depth(&c.b,c.side,4);(x,t.elapsed().as_nanos().max(1))};
            let new=||{let t=Instant::now();let x=traced::fixed_depth(&c.b,c.side,4);(x,t.elapsed().as_nanos().max(1))};
            for rep in 0..3 {
                let ((x,xt),(y,yt))=if ab==(rep%2==0){let x=old();let y=new();(x,y)}else{let y=new();let x=old();(x,y)};
                assert_eq!(x,y,"fixed-work mismatch {i} repeat {rep}");
                if let Some(f)=first{assert_eq!(x,f,"fixed-work nondeterminism {i}");}else{first=Some(x);}
                af.push(format!("{}:{}:{}:{}:{}",x.0,x.1,x.2,x.3,xt));
                bf.push(format!("{}:{}:{}:{}:{}",y.0,y.1,y.2,y.3,yt));
            }
        }
        let proof=|v:Option<u8>|v.map_or("-".into(),|x|x.to_string());
        let fields=vec![i.to_string(),c.opponent.into(),c.pair.to_string(),c.side.mark().to_string(),c.ply.to_string(),c.played.to_string(),
            if ab{"AB".into()}else{"BA".into()},a.pos.to_string(),b.pos.to_string(),au.to_string(),bu.to_string(),
            a.kind.label().into(),b.kind.label().into(),a.depth.to_string(),b.depth.to_string(),proof(a.proven_plies),proof(b.proven_plies),
            a.nodes.to_string(),b.nodes.to_string(),a.qnodes.to_string(),b.qnodes.to_string(),a.tactical_nodes.to_string(),b.tactical_nodes.to_string(),
            (ad as u8).to_string(),(bd as u8).to_string(),escape,af.join(";"),bf.join(";"),
            ox.0.to_string(),ox.1.to_string(),nx.1.to_string(),oo.0.to_string(),oo.1.to_string(),no.1.to_string()];
        println!("{}",fields.join(","));io::stdout().flush().expect("flush");
    }
}
#[cfg(test)]
mod regression{
    #[test] fn capped_holes_match_independent_oracle_for_all_loss_positions(){
        for c in corpus(){for s in [Side::X,Side::O]{traced::audit_holes(&c.b,s);}}
    }

    #[test] fn bounded_danger_and_escape_oracle(){
        let mut b=Board::default();
        for q in [111,112,113]{assert!(b.put(q,Side::O));}
        assert!(after_win3(&b,Side::X,0));
        assert!(!after_win3(&b,Side::X,110));
        assert!(bounded_escape_count(&b,Side::X)>0);
    }
    use super::*;
    use std::{sync::atomic::AtomicBool,time::Duration};
    #[test] fn frozen_loss_corpus_and_independent_root_horizon(){
        let cases=corpus();let mut q=0;
        for c in &cases{mandatory(&c.b,c.side,c.played);q+=traced::audit(&c.b,c.side) as usize;}
        assert!(q>0);
    }
    #[test] fn qscan_matches_original_on_all_loss_prefixes_and_tactical_branches(){
        let cases=corpus();
        for c in &cases{
            for side in [c.side,c.side.other()] {let _=traced::audit_qscan(&c.b,side);}
        }
        let mut b=Board::default();b.put(112,Side::X);b.put(113,Side::O);
        assert_eq!(traced::audit_qscan(&b,Side::X),0);
        let mut b=Board::default();for q in [110,111,112]{b.put(q,Side::X);}
        assert_eq!(traced::audit_qscan(&b,Side::X),2);
        assert_eq!(traced::audit_qscan(&b,Side::O),1);
        // Every intersection of the four line slices is deduplicated, including
        // a builder near an edge and multiple builders.
        for q in [0,1,2,45,60,75]{b.put(q,Side::X);}
        let _=traced::audit_qscan(&b,Side::O);
        let mut seed=0x31c0_affeu32;
        for count in [4,8,16,32,64,128] {
            for _ in 0..16 {
                let mut b=Board::default();
                while b.count()<count {
                    seed=seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    let q=(seed>>8) as usize%AREA;let s=if b.count()%2==0{Side::X}else{Side::O};
                    b.put(q,s);
                }
                for side in [Side::X,Side::O]{let _=traced::audit_qscan(&b,side);}
            }
        }
    }
    #[test] fn short_proof_oracle_covers_double_three_and_remote_counter(){
        let mut b=Board::default();for q in [111,113,97,127]{assert!(b.put(q,Side::X));}
        assert!(short_proof(&b,Side::X,112,5));assert!(!short_proof(&b,Side::X,112,3));
        for q in [3,4,5]{assert!(b.put(q,Side::O));}
        assert!(!short_proof(&b,Side::X,112,5));
    }
    #[test] fn traced_shortcut_and_deadline_fallback(){
        let mut b=Board::default();for q in [109,110,111,112]{assert!(b.put(q,Side::X));}
        let cancel=AtomicBool::new(false);let mut t=traced::TurnTelemetry::default();
        let r=traced::best_move_traced(&b,Side::X,&cancel,Duration::from_millis(1700),&mut t).unwrap();
        assert_eq!(r.proven_plies,Some(1));assert!(short_proof(&b,Side::X,r.pos,1));assert!(t.root_before.is_empty());
        let mut b=Board::default();b.put(112,Side::X);b.put(113,Side::O);
        let r=traced::best_move_traced(&b,Side::X,&cancel,Duration::ZERO,&mut t).unwrap();
        assert_eq!(r.depth,0);assert!(t.root_after.contains(&r.pos));assert_eq!(t.root_before,t.root_after);
        assert!(t.vcf.is_none()&&t.vct.is_none()&&t.defense.is_empty());
    }
}

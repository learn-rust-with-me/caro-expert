// Included in both engine modules. Fixed-depth PVS/quiescence, fresh
// table, same ordering and full root windows. No wall-clock early termination
// except a fail-closed 60-second timeout; no tactical pre-screen in this test.
pub(super) fn fixed_depth(b:&Board,side:Side,depth:u8)->(i32,usize,u64,u64){
    let cancel=AtomicBool::new(false);
    let mut p=Position::new(b,geometry());
    let mut root=p.ordered(side,ROOT_WIDTH,None);
    let mut s=Search{deadline:Instant::now()+Duration::from_secs(60),cancel:&cancel,nodes:0,qnodes:0,
        tt:vec![None;TT_SIZE],killers:[[None;2];MAX_SEARCH_PLY],history:[[0;AREA];2],countermoves:[[None;AREA];2]};
    let mut result=(0,root[0].p);
    for d in 1..=depth{
        if let Some(i)=root.iter().position(|m|m.p==result.1){root.swap(0,i);}
        result=s.root_iteration(&mut p,side,&root,d,-INF,INF).expect("fixed-depth search timed out");
    }
    assert_eq!(&p.b,b);assert!(p.history.is_empty());assert!(b.empty(result.1));
    (result.0,result.1,s.nodes,s.qnodes)
}

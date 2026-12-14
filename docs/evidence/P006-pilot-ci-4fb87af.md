# P006 exact-head CI and full-budget pilot evidence

- Candidate: `4fb87af40843996454664175e3bd39c3e5191863`; baseline `174c920a1eb9321ef1a03da05cef7256d3232223`.
- Run: https://github.com/learn-rust-with-me/caro-expert/actions/runs/49251549824; exact-head match, 2/2 jobs SUCCESS.
- Per OS: 30 library + 11 app + 1 benchmark fixture + 33 self-play example tests = 75 test executions (30 of the example tests duplicate shared engine/board tests). Zero failures.
- Sequential and optional two-lane benchmarks: 20 samples per mode per OS, 80 total. All recorded wall times <=2000 ms, worst 1700 ms in each mode/OS. Benchmark recorded timings without --strict; compared afterward to threshold. Six tactical fixture positions per mode/OS had positive proofs on both repeats (12/20), four positions use PVS (8/20).
- The optional two-lane results do not consistently improve depth; one Windows quiet-midgame run completed depth 9 instead of 10; one Ubuntu early run reached depth 12 in sequential and not in parallel. Depth comparisons alone do not establish strength. Node counters for parallel mode describe selected lane only. No default parallel activation.
- Linux pilot: seed 42, two distinct openings (3 and 5), two color-swapped pairs, full 1700 ms per turn, max 225 plies, sequential. Candidate 3 wins / 1 loss / 0 draws / 0 caps, observed score 75%, worst move wall time 1700 ms. Pair scores 1.0 and 0.5; printed descriptive paired bootstrap interval [0.50,1.00]. Only four games; cannot establish a reliable Elo or superiority claim. No move-level replay trace in this pilot.
- Smoke tests on both OS capped at 12 plies (25 ms); not strength measurements. Caps are not draws.
- Artifact: https://github.com/learn-rust-with-me/caro-expert/actions/runs/49251549824/artifacts/16734455996; digest `sha256:54814e359e14cb77c6e51e69165708296c644f1424ddf39bd796ba14ba9c9d8b` (GitHub-reported, not independently rehashed).
- Earlier CI run 49251180314: 74 test executions per OS and release builds passed, benchmark failed due to terminal quiet-midgame fixture. Fixed and validated at the candidate above.
- Optimization experiment `fb17bc77cf5db40c1e754be76e0cc515cec20229` on candidate/p006-incremental-tactics is a separate unaccepted source. This evidence must not be reused as its exact-head performance or strength evidence.
- Physical desktop UAT, frame-time and click-to-visible: NOT_RUN / NOT_MEASURED. P005 complete Lazy SMP and P006 long-form strength acceptance not closed. No promotion or release.

## Original job-log excerpts

### validate (windows-latest)

Job https://github.com/learn-rust-with-me/caro-expert/actions/runs/49251549824/job/151522616272; 1080 log lines read.

```text
2026-12-14T09:13:50.0489931Z test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.19s
2026-12-14T09:13:50.0896647Z test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
2026-12-14T09:13:50.1040621Z test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
2026-12-14T09:13:50.3059654Z test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.19s
2026-12-14T09:16:30.9439667Z case,run,kind,depth,proven_plies,nodes,qnodes,tactical_nodes,engine_ms,wall_ms,nodes_per_sec,row,col
2026-12-14T09:16:32.6440603Z opening,1,PVS,10,,578546,408845,18,1700,1700,340325,7,9
2026-12-14T09:16:34.3440822Z opening,2,PVS,10,,573989,399669,18,1700,1700,337649,7,9
2026-12-14T09:16:36.0441220Z early,1,PVS,11,,463735,373277,52063,1700,1700,303409,6,9
2026-12-14T09:16:37.7442363Z early,2,PVS,11,,340285,266828,52063,1700,1700,230791,6,9
2026-12-14T09:16:37.7459280Z midgame-a,1,VCF,0,3,0,0,2,0,0,46403,9,6
2026-12-14T09:16:37.7460044Z midgame-a,2,VCF,0,3,0,0,2,0,0,51413,9,6
2026-12-14T09:16:37.7461499Z midgame-b,1,VCF,0,3,0,0,2,0,0,29850,6,10
2026-12-14T09:16:37.7462029Z midgame-b,2,VCF,0,3,0,0,2,0,0,32786,6,10
2026-12-14T09:16:39.4445284Z screenshot,1,PVS,9,,423885,375938,38926,1700,1700,272240,10,8
2026-12-14T09:16:41.1445355Z screenshot,2,PVS,9,,391609,344671,38926,1700,1700,253254,10,8
2026-12-14T09:16:41.1446123Z vcf-chain,1,VCF,0,5,0,0,4,0,0,40691,8,8
2026-12-14T09:16:41.1447436Z vcf-chain,2,VCF,0,5,0,0,4,0,0,35938,8,8
2026-12-14T09:16:41.1453266Z vct-cross,1,VCT,0,5,0,0,219,0,0,962214,8,8
2026-12-14T09:16:41.1455347Z vct-cross,2,VCT,0,5,0,0,219,0,0,470866,8,8
2026-12-14T09:16:42.8281234Z quiet-midgame-16,1,PVS,10,,339749,287828,41205,1682,1682,226437,9,8
2026-12-14T09:16:44.5281570Z quiet-midgame-16,2,PVS,10,,333025,276328,41205,1700,1700,220134,9,8
2026-12-14T09:16:44.5282321Z quiet-midgame-22,1,VCF,0,5,0,0,4,0,0,67114,9,7
2026-12-14T09:16:44.5282843Z quiet-midgame-22,2,VCF,0,5,0,0,4,0,0,68493,9,7
2026-12-14T09:16:44.5283225Z quiet-midgame-28,1,VCF,0,3,0,0,2,0,0,38167,8,7
2026-12-14T09:16:44.5283774Z quiet-midgame-28,2,VCF,0,3,0,0,2,0,0,45351,8,7
2026-12-14T09:16:44.5284183Z worst_wall_ms=1700, pvs_runs=8, proven_runs=12, budget_ms=1700
2026-12-14T09:16:54.1334402Z case,run,kind,depth,proven_plies,nodes,qnodes,tactical_nodes,engine_ms,wall_ms,nodes_per_sec,row,col
2026-12-14T09:16:55.8336944Z opening,1,PVS,10,,502324,352191,18,1700,1700,295455,7,9
2026-12-14T09:16:57.4435768Z opening,2,PVS,10,,417370,281934,18,1609,1609,259276,7,9
2026-12-14T09:16:59.1438381Z early,1,PVS,11,,378004,304555,52063,1700,1700,252948,6,9
2026-12-14T09:17:00.8440635Z early,2,PVS,11,,425583,339094,52063,1700,1700,280936,6,9
2026-12-14T09:17:00.8444019Z midgame-a,1,VCF,0,3,0,0,2,0,0,5887,9,6
2026-12-14T09:17:00.8446728Z midgame-a,2,VCF,0,3,0,0,2,0,0,7584,9,6
2026-12-14T09:17:00.8450172Z midgame-b,1,VCF,0,3,0,0,2,0,0,6660,6,10
2026-12-14T09:17:00.8452279Z midgame-b,2,VCF,0,3,0,0,2,0,0,9293,6,10
2026-12-14T09:17:02.5455868Z screenshot,1,PVS,9,,408403,361606,38926,1700,1700,263104,10,8
2026-12-14T09:17:04.2459804Z screenshot,2,PVS,9,,420656,369512,38926,1700,1700,270293,10,8
2026-12-14T09:17:04.2463848Z vcf-chain,1,VCF,0,5,0,0,4,0,0,9354,8,8
2026-12-14T09:17:04.2466433Z vcf-chain,2,VCF,0,5,0,0,4,0,0,16122,8,8
2026-12-14T09:17:04.2470351Z vct-cross,1,VCT,0,5,0,0,219,0,0,620924,8,8
2026-12-14T09:17:04.2473519Z vct-cross,2,VCT,0,5,0,0,219,0,0,710347,8,8
2026-12-14T09:17:05.9477426Z quiet-midgame-16,1,PVS,9,,329589,279915,41205,1700,1700,218087,9,8
2026-12-14T09:17:07.6480549Z quiet-midgame-16,2,PVS,10,,319412,263869,41205,1700,1700,212097,9,8
2026-12-14T09:17:07.6483742Z quiet-midgame-22,1,VCF,0,5,0,0,4,0,0,10726,9,7
2026-12-14T09:17:07.6486793Z quiet-midgame-22,2,VCF,0,5,0,0,4,0,0,14129,9,7
2026-12-14T09:17:07.6489604Z quiet-midgame-28,1,VCF,0,3,0,0,2,0,0,8000,8,7
2026-12-14T09:17:07.6492154Z quiet-midgame-28,2,VCF,0,3,0,0,2,0,0,8492,8,7
2026-12-14T09:17:07.6492780Z worst_wall_ms=1700, pvs_runs=8, proven_runs=12, budget_ms=1700
2026-12-14T09:16:52.7255994Z baseline=174c920a1eb9321ef1a03da05cef7256d3232223,candidate=4fb87af40843996454664175e3bd39c3e5191863,seed=42,pairs=1,budget_ms=25,max_plies=12,parallel=false
2026-12-14T09:16:52.7258641Z pair,opening,candidate_side,result,plies,max_move_wall_ms,candidate_nodes,baseline_nodes,game_wall_ms
2026-12-14T09:16:52.9263855Z 1,3,X,cap,12,25,26426,63643,200
2026-12-14T09:16:53.1247001Z 1,3,O,cap,12,25,27120,73413,198
2026-12-14T09:16:53.1247596Z wins=0,losses=0,draws=0,capped=2,completed_pairs=0
2026-12-14T09:16:53.1248176Z strength_estimate=unavailable_censored_pairs
```

- Set up job: success
- Run actions/checkout@v4: success
- Run dtolnay/rust-toolchain@stable: success
- Linux build dependencies: skipped
- Validate Windows operator harness syntax: success
- Run cargo test --locked --all-targets: success
- Run cargo build --locked --release: success
- Expert release benchmark (record measurements): success
- Paired self-play smoke (not strength acceptance): success
- Optional parallel lane benchmark (record only): success
- P006 full-budget paired pilot (Linux candidate only): skipped
- Preserve P006 pilot evidence: skipped
- Post Run actions/checkout@v4: success
- Complete job: success

### validate (ubuntu-latest)

Job https://github.com/learn-rust-with-me/caro-expert/actions/runs/49251549824/job/151522616771; 1662 log lines read.

```text
2026-12-14T09:12:43.0354087Z test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s
2026-12-14T09:12:43.0614595Z test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
2026-12-14T09:12:43.0634724Z test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
2026-12-14T09:12:43.1764957Z test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s
2026-12-14T09:14:19.8809970Z case,run,kind,depth,proven_plies,nodes,qnodes,tactical_nodes,engine_ms,wall_ms,nodes_per_sec,row,col
2026-12-14T09:14:21.5812381Z opening,1,PVS,10,,855990,627735,18,1700,1700,503533,7,9
2026-12-14T09:14:23.2811485Z opening,2,PVS,10,,860062,630307,18,1700,1700,505928,7,9
2026-12-14T09:14:24.9812006Z early,1,PVS,11,,776350,639493,52063,1700,1700,487301,6,9
2026-12-14T09:14:26.4174561Z early,2,PVS,12,,649515,527212,52063,1436,1436,488462,6,9
2026-12-14T09:14:26.4174860Z midgame-a,1,VCF,0,3,0,0,2,0,0,94611,9,6
2026-12-14T09:14:26.4175121Z midgame-a,2,VCF,0,3,0,0,2,0,0,143184,9,6
2026-12-14T09:14:26.4175322Z midgame-b,1,VCF,0,3,0,0,2,0,0,115540,6,10
2026-12-14T09:14:26.4175684Z midgame-b,2,VCF,0,3,0,0,2,0,0,146573,6,10
2026-12-14T09:14:28.1177176Z screenshot,1,PVS,10,,721460,655112,38926,1700,1700,447284,10,8
2026-12-14T09:14:29.8177640Z screenshot,2,PVS,10,,712293,636685,38926,1700,1700,441893,10,8
2026-12-14T09:14:29.8178077Z vcf-chain,1,VCF,0,5,0,0,4,0,0,128250,8,8
2026-12-14T09:14:29.8178366Z vcf-chain,2,VCF,0,5,0,0,4,0,0,178443,8,8
2026-12-14T09:14:29.8178658Z vct-cross,1,VCT,0,5,0,0,219,0,0,2290507,8,8
2026-12-14T09:14:29.8178951Z vct-cross,2,VCT,0,5,0,0,219,0,0,2796541,8,8
2026-12-14T09:14:31.5180153Z quiet-midgame-16,1,PVS,10,,579961,491649,41205,1700,1700,365391,9,8
2026-12-14T09:14:33.2179919Z quiet-midgame-16,2,PVS,11,,575686,469382,41205,1700,1700,362876,9,8
2026-12-14T09:14:33.2180373Z quiet-midgame-22,1,VCF,0,5,0,0,4,0,0,101949,9,7
2026-12-14T09:14:33.2180658Z quiet-midgame-22,2,VCF,0,5,0,0,4,0,0,142643,9,7
2026-12-14T09:14:33.2180930Z quiet-midgame-28,1,VCF,0,3,0,0,2,0,0,73311,8,7
2026-12-14T09:14:33.2181220Z quiet-midgame-28,2,VCF,0,3,0,0,2,0,0,95863,8,7
2026-12-14T09:14:33.2181612Z worst_wall_ms=1700, pvs_runs=8, proven_runs=12, budget_ms=1700
2026-12-14T09:14:37.1921710Z case,run,kind,depth,proven_plies,nodes,qnodes,tactical_nodes,engine_ms,wall_ms,nodes_per_sec,row,col
2026-12-14T09:14:38.8924980Z opening,1,PVS,10,,815234,595086,18,1700,1700,479500,7,9
2026-12-14T09:14:40.5926944Z opening,2,PVS,10,,826189,595731,18,1700,1700,485963,7,9
2026-12-14T09:14:42.2928258Z early,1,PVS,11,,725008,597276,52063,1700,1700,457073,6,9
2026-12-14T09:14:43.9929283Z early,2,PVS,11,,684654,553657,52063,1700,1700,433336,6,9
2026-12-14T09:14:43.9930213Z midgame-a,1,VCF,0,3,0,0,2,0,0,7484,9,6
2026-12-14T09:14:43.9931720Z midgame-a,2,VCF,0,3,0,0,2,0,0,15834,9,6
2026-12-14T09:14:43.9933277Z midgame-b,1,VCF,0,3,0,0,2,0,0,12033,6,10
2026-12-14T09:14:43.9934718Z midgame-b,2,VCF,0,3,0,0,2,0,0,17279,6,10
2026-12-14T09:14:45.6937261Z screenshot,1,PVS,10,,699185,634372,38926,1700,1700,434158,10,8
2026-12-14T09:14:47.3938338Z screenshot,2,PVS,10,,696012,624913,38926,1700,1700,432291,10,8
2026-12-14T09:14:47.3939539Z vcf-chain,1,VCF,0,5,0,0,4,0,0,15480,8,8
2026-12-14T09:14:47.3940815Z vcf-chain,2,VCF,0,5,0,0,4,0,0,32117,8,8
2026-12-14T09:14:47.3942658Z vct-cross,1,VCT,0,5,0,0,219,0,0,1283057,8,8
2026-12-14T09:14:47.3944262Z vct-cross,2,VCT,0,5,0,0,219,0,0,1351668,8,8
2026-12-14T09:14:49.0947128Z quiet-midgame-16,1,PVS,10,,558638,473774,41205,1700,1700,352827,9,8
2026-12-14T09:14:50.7947075Z quiet-midgame-16,2,PVS,11,,575412,468588,41205,1700,1700,362714,9,8
2026-12-14T09:14:50.7948700Z quiet-midgame-22,1,VCF,0,5,0,0,4,0,0,14056,9,7
2026-12-14T09:14:50.7950803Z quiet-midgame-22,2,VCF,0,5,0,0,4,0,0,20888,9,7
2026-12-14T09:14:50.7951419Z quiet-midgame-28,1,VCF,0,3,0,0,2,0,0,19818,8,7
2026-12-14T09:14:50.7952852Z quiet-midgame-28,2,VCF,0,3,0,0,2,0,0,15803,8,7
2026-12-14T09:14:50.7953179Z worst_wall_ms=1700, pvs_runs=8, proven_runs=12, budget_ms=1700
2026-12-14T09:14:36.6729441Z baseline=174c920a1eb9321ef1a03da05cef7256d3232223,candidate=4fb87af40843996454664175e3bd39c3e5191863,seed=42,pairs=1,budget_ms=25,max_plies=12,parallel=false
2026-12-14T09:14:36.6730312Z pair,opening,candidate_side,result,plies,max_move_wall_ms,candidate_nodes,baseline_nodes,game_wall_ms
2026-12-14T09:14:36.8735300Z 1,3,X,cap,12,25,45064,104991,200
2026-12-14T09:14:37.0488878Z 1,3,O,cap,12,25,56619,81410,175
2026-12-14T09:14:37.0489290Z wins=0,losses=0,draws=0,capped=2,completed_pairs=0
2026-12-14T09:14:37.0489572Z strength_estimate=unavailable_censored_pairs
2026-12-14T09:14:50.9459904Z baseline=174c920a1eb9321ef1a03da05cef7256d3232223,candidate=4fb87af40843996454664175e3bd39c3e5191863,seed=42,pairs=2,budget_ms=1700,max_plies=225,parallel=false
2026-12-14T09:14:50.9460659Z pair,opening,candidate_side,result,plies,max_move_wall_ms,candidate_nodes,baseline_nodes,game_wall_ms
2026-12-14T09:15:02.0885082Z 1,3,X,win,29,1700,3848013,3207033,11142
2026-12-14T09:15:08.7233596Z 1,3,O,win,28,1700,1432719,3639796,6634
2026-12-14T09:15:28.8537199Z 2,5,X,win,31,1700,6854915,5208843,20130
2026-12-14T09:15:47.8612624Z 2,5,O,loss,31,1700,6480036,6295504,19007
2026-12-14T09:15:47.8614723Z wins=3,losses=1,draws=0,capped=0,completed_pairs=2
2026-12-14T09:15:47.8615108Z candidate_score=0.7500
2026-12-14T09:15:47.8615838Z paired_bootstrap_95_interval=0.5000,1.0000; descriptive only, small/repeated openings and wall-time variance limit inference
```

- Set up job: success
- Run actions/checkout@v4: success
- Run dtolnay/rust-toolchain@stable: success
- Linux build dependencies: success
- Validate Windows operator harness syntax: skipped
- Run cargo test --locked --all-targets: success
- Run cargo build --locked --release: success
- Expert release benchmark (record measurements): success
- Paired self-play smoke (not strength acceptance): success
- Optional parallel lane benchmark (record only): success
- P006 full-budget paired pilot (Linux candidate only): success
- Preserve P006 pilot evidence: success
- Post Run actions/checkout@v4: success
- Complete job: success

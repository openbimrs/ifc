# Codec and entity-graph baseline

The reference measurement for #14 (entity graph) and #119 (STEP codec),
taken with the harness and method in [`README.md`](README.md#codec-and-entity-graph-baselines).
Compare a change against a fresh base run on the same machine with
`benchmarks/baseline.py compare`, not against these absolute numbers from
another machine.

**Quiet-window measurement.** Every run started with the 1-minute load below
3 and ended below 4; the per-run loads are listed below. Three earlier
attempts at the large scale (same build, same day) ended with the load at
4.9, 16.6 and 6.7, were discarded by the load gate and are not in the table.

## Environment

- date: 2026-10-04, 10:16-10:31 UTC
- harness: `crates/ifc-step/benches/baseline` at commit 371cf8cb (the run
  script recorded its parent, 70a1edb9, as the working tree was not yet
  committed; the measured sources are those of 371cf8cb)
- machine: Intel Xeon w7-3565X, 20 cores (1 thread per core), 16 MiB L3,
  63 GiB RAM, shared VM
- pinning: `taskset -c 12-19` (8 logical CPUs; `available_parallelism` = 8)
- OS: Debian GNU/Linux 13 (trixie), kernel 6.12.105+deb13-cloud-amd64,
  glibc malloc
- toolchain: rustc 1.88.0 (6b00bc388 2025-06-23)
- profile: `cargo bench` = workspace release profile (opt-level 3, thin LTO,
  1 codegen unit)
- plan: 3 warm-up then 20 samples per benchmark (large: 2 then 10), 3
  separate processes per scale, rounds interleaved
- command: `benchmarks/run-baseline.sh` with its defaults

Load (1/5/15 min) before and after each process:

- run1-fixtures.json: load before 2.58 5.29 6.24, after 2.58 5.29 6.24
- run2-fixtures.json: load before 2.56 4.06 5.52, after 2.56 4.06 5.52
- run3-fixtures.json: load before 2.61 3.53 4.98, after 2.61 3.53 4.98
- run1-small.json: load before 2.58 5.29 6.24, after 2.69 5.27 6.23
- run2-small.json: load before 2.56 4.06 5.52, after 2.56 4.06 5.52
- run3-small.json: load before 2.61 3.53 4.98, after 2.61 3.53 4.98
- run1-crossover.json: load before 2.69 5.27 6.23, after 2.90 5.22 6.21
- run2-crossover.json: load before 2.56 4.06 5.52, after 2.47 3.99 5.48
- run3-crossover.json: load before 2.61 3.53 4.98, after 3.38 3.67 5.00
- run1-large.json: load before 2.90 5.22 6.21, after 3.60 4.52 5.75
- run2-large.json: load before 2.47 3.99 5.48, after 3.53 3.86 5.17
- run3-large.json: load before 2.75 3.44 4.84, after 3.67 3.65 4.68

## Results

Median and interquartile range pool every sample of the three processes;
"run medians" is the range of the three per-process medians (run-to-run
noise). Heap figures come from the counting allocator, one untimed call
each; see the README for what they include and exclude. Lookup, iteration
and by-type queries allocate nothing to report.

| workload | entities | bench | median ms | IQR ms | MAD ms | run medians ms | heap retained MB | heap peak MB |
| --- | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| meshing_coverage | 230 | step.read.eager | 0.1716 | 0.1700..0.1744 | 0.0024 | 0.1708..0.1718 | 0.09 | 0.11 |
| meshing_coverage | 230 | step.read.lazy | 0.1444 | 0.1413..0.1530 | 0.0043 | 0.1433..0.1521 | 0.06 | 0.07 |
| meshing_coverage | 230 | step.read.mapped | 0.1510 | 0.1496..0.1540 | 0.0018 | 0.1502..0.1516 | 0.04 | 0.06 |
| meshing_coverage | 230 | step.decode_all.1 | 0.1478 | 0.1462..0.1502 | 0.0019 | 0.1476..0.1486 | 0.04 | 0.05 |
| meshing_coverage | 230 | step.decode_all.8 | 0.1909 | 0.1776..0.2065 | 0.0141 | 0.1874..0.1961 | 0.04 | 0.05 |
| meshing_coverage | 230 | step.write | 0.1465 | 0.1446..0.1501 | 0.0023 | 0.1446..0.1486 | 0.01 | 0.06 |
| meshing_coverage | 230 | model.construct | 0.0207 | 0.0201..0.0212 | 0.0005 | 0.0206..0.0209 | 0.03 | 0.04 |
| meshing_coverage | 230 | model.lookup | 0.0022 | 0.0022..0.0022 | 0.0000 | 0.0022..0.0022 |  |  |
| meshing_coverage | 230 | model.iterate | 0.0022 | 0.0022..0.0022 | 0.0000 | 0.0022..0.0022 |  |  |
| meshing_coverage | 230 | model.by_type | 0.0028 | 0.0028..0.0029 | 0.0000 | 0.0028..0.0029 |  |  |
| meshing_coverage | 230 | model.traverse | 0.0158 | 0.0153..0.0164 | 0.0005 | 0.0157..0.0159 | 0.00 | 0.01 |
| meshing_coverage | 230 | model.reverse_index | 0.0256 | 0.0251..0.0262 | 0.0005 | 0.0254..0.0258 | 0.03 | 0.04 |
| issue_098_wall_W | 1,031 | step.read.eager | 0.6544 | 0.6473..0.6631 | 0.0077 | 0.6470..0.6592 | 0.35 | 0.39 |
| issue_098_wall_W | 1,031 | step.read.lazy | 0.5905 | 0.5851..0.5978 | 0.0064 | 0.5885..0.5921 | 0.23 | 0.37 |
| issue_098_wall_W | 1,031 | step.read.mapped | 0.6010 | 0.5920..0.6078 | 0.0082 | 0.5928..0.6043 | 0.17 | 0.31 |
| issue_098_wall_W | 1,031 | step.decode_all.1 | 0.6135 | 0.6075..0.6184 | 0.0056 | 0.6126..0.6177 | 0.17 | 0.19 |
| issue_098_wall_W | 1,031 | step.decode_all.8 | 0.3225 | 0.2981..0.3456 | 0.0246 | 0.3008..0.3359 | 0.17 | 0.19 |
| issue_098_wall_W | 1,031 | step.write | 0.6472 | 0.6387..0.6662 | 0.0108 | 0.6378..0.6631 | 0.06 | 0.31 |
| issue_098_wall_W | 1,031 | model.construct | 0.0650 | 0.0638..0.0664 | 0.0013 | 0.0643..0.0655 | 0.07 | 0.16 |
| issue_098_wall_W | 1,031 | model.lookup | 0.0099 | 0.0099..0.0100 | 0.0000 | 0.0099..0.0100 |  |  |
| issue_098_wall_W | 1,031 | model.iterate | 0.0100 | 0.0099..0.0100 | 0.0000 | 0.0099..0.0100 |  |  |
| issue_098_wall_W | 1,031 | model.by_type | 0.0065 | 0.0065..0.0065 | 0.0000 | 0.0065..0.0065 |  |  |
| issue_098_wall_W | 1,031 | model.traverse | 0.1504 | 0.1494..0.1535 | 0.0012 | 0.1497..0.1506 | 0.00 | 0.01 |
| issue_098_wall_W | 1,031 | model.reverse_index | 0.0997 | 0.0983..0.1018 | 0.0015 | 0.0990..0.1005 | 0.13 | 0.15 |
| shared_point_faceted_brep | 6,393 | step.read.eager | 3.06 | 3.04..3.08 | 0.0261 | 3.02..3.08 | 1.54 | 1.55 |
| shared_point_faceted_brep | 6,393 | step.read.lazy | 2.77 | 2.76..2.81 | 0.0229 | 2.76..2.79 | 0.90 | 1.46 |
| shared_point_faceted_brep | 6,393 | step.read.mapped | 2.84 | 2.81..2.89 | 0.0417 | 2.81..2.89 | 0.67 | 1.23 |
| shared_point_faceted_brep | 6,393 | step.decode_all.1 | 3.02 | 2.99..3.05 | 0.0259 | 2.99..3.05 | 0.86 | 0.92 |
| shared_point_faceted_brep | 6,393 | step.decode_all.8 | 1.05 | 0.9806..1.20 | 0.0903 | 1.03..1.14 | 0.86 | 0.92 |
| shared_point_faceted_brep | 6,393 | step.write | 2.86 | 2.83..2.88 | 0.0261 | 2.83..2.87 | 0.22 | 1.38 |
| shared_point_faceted_brep | 6,393 | model.construct | 0.3840 | 0.3811..0.3898 | 0.0038 | 0.3802..0.3907 | 0.30 | 0.67 |
| shared_point_faceted_brep | 6,393 | model.lookup | 0.0654 | 0.0648..0.0659 | 0.0006 | 0.0647..0.0661 |  |  |
| shared_point_faceted_brep | 6,393 | model.iterate | 0.0645 | 0.0642..0.0648 | 0.0004 | 0.0640..0.0647 |  |  |
| shared_point_faceted_brep | 6,393 | model.by_type | 0.0280 | 0.0279..0.0282 | 0.0001 | 0.0279..0.0282 |  |  |
| shared_point_faceted_brep | 6,393 | model.traverse | 0.4984 | 0.4655..0.5311 | 0.0330 | 0.4676..0.5383 | 0.00 | 0.32 |
| shared_point_faceted_brep | 6,393 | model.reverse_index | 0.7227 | 0.7040..0.7694 | 0.0268 | 0.7038..0.7793 | 0.80 | 0.80 |
| small (1800 walls) | 18,008 | step.read.eager | 10.65 | 10.61..10.73 | 0.0565 | 10.63..10.69 | 6.48 | 6.72 |
| small (1800 walls) | 18,008 | step.read.lazy | 9.52 | 9.47..9.63 | 0.0800 | 9.41..9.64 | 3.50 | 5.75 |
| small (1800 walls) | 18,008 | step.read.mapped | 9.47 | 9.06..9.54 | 0.1561 | 7.88..9.55 | 2.58 | 4.83 |
| small (1800 walls) | 18,008 | step.decode_all.1 | 10.44 | 10.38..11.45 | 0.0784 | 10.36..11.47 | 3.79 | 4.04 |
| small (1800 walls) | 18,008 | step.decode_all.8 | 3.28 | 3.12..3.51 | 0.2370 | 3.16..3.32 | 3.79 | 4.04 |
| small (1800 walls) | 18,008 | step.write | 10.81 | 10.74..10.90 | 0.0820 | 10.76..10.89 | 0.92 | 5.56 |
| small (1800 walls) | 18,008 | model.construct | 1.19 | 1.17..1.19 | 0.0102 | 1.17..1.19 | 1.08 | 2.58 |
| small (1800 walls) | 18,008 | model.lookup | 0.2174 | 0.2138..0.2315 | 0.0055 | 0.2132..0.2323 |  |  |
| small (1800 walls) | 18,008 | model.iterate | 0.2256 | 0.2203..0.2341 | 0.0059 | 0.2205..0.2348 |  |  |
| small (1800 walls) | 18,008 | model.by_type | 0.0251 | 0.0250..0.0251 | 0.0001 | 0.0249..0.0251 |  |  |
| small (1800 walls) | 18,008 | model.traverse | 2.68 | 2.67..2.80 | 0.0144 | 2.67..2.82 | 0.00 | 0.00 |
| small (1800 walls) | 18,008 | model.reverse_index | 2.08 | 2.07..2.10 | 0.0147 | 2.08..2.10 | 2.18 | 2.58 |
| crossover (8000 walls) | 80,008 | step.read.eager | 48.98 | 48.09..50.73 | 0.9181 | 48.18..49.14 | 27.60 | 27.60 |
| crossover (8000 walls) | 80,008 | step.read.lazy | 15.39 | 14.37..17.24 | 1.65 | 14.60..17.35 | 14.54 | 20.81 |
| crossover (8000 walls) | 80,008 | step.read.mapped | 15.28 | 13.73..17.60 | 1.72 | 13.56..18.01 | 10.36 | 16.64 |
| crossover (8000 walls) | 80,008 | step.decode_all.1 | 47.75 | 47.18..48.46 | 0.6117 | 47.07..48.47 | 16.85 | 17.85 |
| crossover (8000 walls) | 80,008 | step.decode_all.8 | 7.30 | 7.21..12.56 | 0.1656 | 7.22..12.71 | 16.85 | 17.85 |
| crossover (8000 walls) | 80,008 | step.write | 55.70 | 54.72..58.02 | 1.30 | 54.74..57.37 | 4.18 | 23.90 |
| crossover (8000 walls) | 80,008 | model.construct | 6.29 | 6.17..6.44 | 0.1311 | 6.15..6.45 | 4.36 | 10.36 |
| crossover (8000 walls) | 80,008 | model.lookup | 1.52 | 1.51..1.53 | 0.0102 | 1.51..1.53 |  |  |
| crossover (8000 walls) | 80,008 | model.iterate | 1.56 | 1.55..1.58 | 0.0124 | 1.55..1.58 |  |  |
| crossover (8000 walls) | 80,008 | model.by_type | 0.1207 | 0.1199..0.1218 | 0.0009 | 0.1190..0.1211 |  |  |
| crossover (8000 walls) | 80,008 | model.traverse | 13.47 | 13.17..13.79 | 0.3076 | 12.61..13.72 | 0.00 | 0.00 |
| crossover (8000 walls) | 80,008 | model.reverse_index | 12.20 | 11.90..13.12 | 0.5059 | 11.75..13.38 | 9.14 | 10.31 |
| large (180000 walls) | 1,800,008 | step.read.eager | 1261 | 1235..1271 | 19.94 | 1231..1281 | 561.03 | 561.03 |
| large (180000 walls) | 1,800,008 | step.read.lazy | 433 | 411..453 | 20.63 | 404..451 | 280.21 | 408.34 |
| large (180000 walls) | 1,800,008 | step.read.mapped | 423 | 403..439 | 19.17 | 403..428 | 179.74 | 307.87 |
| large (180000 walls) | 1,800,008 | step.decode_all.1 | 1341 | 1329..1353 | 12.39 | 1328..1348 | 379.03 | 395.03 |
| large (180000 walls) | 1,800,008 | step.decode_all.8 | 247 | 244..322 | 9.66 | 244..328 | 379.03 | 395.03 |
| large (180000 walls) | 1,800,008 | step.write | 1707 | 1690..1769 | 23.00 | 1692..1786 | 100.47 | 492.15 |
| large (180000 walls) | 1,800,008 | model.construct | 235 | 223..235 | 2.45 | 223..235 | 83.73 | 179.73 |
| large (180000 walls) | 1,800,008 | model.lookup | 93.23 | 92.54..106 | 1.85 | 92.87..106 |  |  |
| large (180000 walls) | 1,800,008 | model.iterate | 96.73 | 95.84..108 | 1.76 | 95.34..109 |  |  |
| large (180000 walls) | 1,800,008 | model.by_type | 5.47 | 5.35..6.70 | 0.1684 | 5.30..6.71 |  |  |
| large (180000 walls) | 1,800,008 | model.traverse | 628 | 625..704 | 8.63 | 625..704 | 0.00 | 0.00 |
| large (180000 walls) | 1,800,008 | model.reverse_index | 573 | 569..644 | 4.59 | 569..647 | 184.88 | 184.88 |

## Extra-work probe

`--probe` walks every traversal twice. Measured right after the table, in
one process each, load 2.96 before and 3.05 after:

| workload | `model.traverse` plain | with `--probe` | ratio | visited (asserted) |
| --- | ---: | ---: | ---: | --- |
| small (1800 walls) | 2.67 ms (IQR 2.66..2.68) | 5.35 ms (5.35..5.36) | 2.00 | 32,400 -> 64,800 |
| crossover (8000 walls) | 13.39 ms (13.28..13.51) | 28.99 ms (27.38..29.24) | 2.17 | 144,000 -> 288,000 |

The asserted visit count doubles exactly and the time about doubles, so the
benchmark measures the walk and the walk is not optimised away. The same two
processes also show the noise floor between processes: rows the probe does
not touch moved by up to 12% (`step.read.mapped` on small, -12%;
`step.read.eager`, `step.write`, +7..9%), which is why `compare` asks
for three runs a side and for the per-run medians to separate.

## Reading the numbers

Observations for orientation, not claims:

- The lazy and mapped reads beat the eager read most where the input is at
  or above 4 MiB and validation runs on 8 threads (crossover 3.2x, large
  2.9x); below it (small, fixtures) they are 10-20% faster.
- `decode_all(8)` after a lazy read is 5.4x faster than `decode_all(1)`
  on the large model; lazy read plus `decode_all(8)` (680 ms) is about
  half the eager read (1,261 ms) at the large scale.
- The decoded large model holds ~561 MB of heap for 1.8 M entities (about
  327 B per entity); a mapped lazy model holds 180 MB before decoding, the
  owned-buffer lazy model 280 MB (the extra ~100 MB is the copied source).
- `step.write` peaks at ~4.9x its output size on the heap (492 MB for a
  100 MB file): it builds the whole generic exchange before writing.
- `model.construct` retains 84 MB on the large scale: the storage, order
  and type index alone, since the entities it inserts were allocated
  before the call.
- `model.traverse` and `model.reverse_index` grow faster than linearly
  between small and large (234x and 275x for 100x the entities); cache
  misses are the likely reason, unverified.

## Property resolution (#352)

The exact property resolver over every wall of the generated IFC4 workload
(`crates/ifc-properties/benches/properties`, see the
[README](README.md#property-resolution)), before and after the relation
index and the precomputed schema chains of #352.

**Quiet-window measurement.** Every run started with the 1-minute load below
3 and ended below 4 (`run-baseline.sh`'s gate); one `before` attempt at
`props-10k` ended at 4.00, was discarded and repeated. Another agent was
building on the machine during the session; the gate held the runs until
it was quiet.

### Environment

- date: 2026-10-04, 13:03-15:22 UTC
- machine: Intel Xeon w7-3565X, 20 cores, 63 GiB RAM, shared VM; pinned
  with `taskset -c 12-19` (8 logical CPUs)
- OS: Debian GNU/Linux 13 (trixie), kernel 6.12.105+deb13-cloud-amd64,
  glibc malloc
- toolchain: rustc 1.88.0 (6b00bc388 2025-06-23); `cargo bench` profile
  (opt-level 3, thin LTO, 1 codegen unit)
- **after**: commit 8589bea7 (the run script reports it dirty: only the
  changelogs and these notes were uncommitted)
- **before**: `main` at 652104d1 with this bench copied in and
  `PropertyIndex` replaced by a shim whose methods call the free functions
  once per object, which is what a caller had to do before #352; the
  same workload, answers and checksums
- plans: after, 3 warm-up + 20 samples (`props-100k`: 2 + 10); before,
  1 + 5 at `props-1k`, 0 + 3 for `per_call.100` at `props-10k` and
  `props-100k`; 3 processes a side, except the single before sample of
  `every_object` at `props-10k`
- loads (1 min, before/after each process): after 1.21-2.71; before
  1.18-2.94; all below the gate

### Results

Medians in milliseconds; the checksums of every `before` row equal the
`after` row's, so both resolved the same answers.

| workload | bench | before | after | after/before |
| --- | --- | ---: | ---: | ---: |
| props-1k (1,000 walls) | `exact_property.every_object` | 9,054 | 18.03 | 0.002 |
| props-1k | `exact_properties.every_object` | 9,204 | 47.19 | 0.005 |
| props-1k | `exact_property.per_call.100` | 935 | 93.67 | 0.100 |
| props-10k (10,000 walls) | `exact_property.every_object` | 813,965 (1 sample) | 195 | 0.0002 |
| props-10k | `exact_property.per_call.100` | 10,696 | 1,140 | 0.107 |
| props-100k (100,000 walls) | `exact_property.every_object` | ~113,000,000 (extrapolated, ~31 h) | 2,017 | |
| props-100k | `exact_property.per_call.100` | 113,310 | 17,405 | 0.154 |

`benchmarks/baseline.py compare` over the same runs calls every comparable
row "faster" (the `props-10k` `every_object` row has one before sample and
is reported from the run itself):

| workload | bench | base median ms | new median ms | new/base | verdict |
| --- | --- | ---: | ---: | ---: | --- |
| props-1k (1000 walls) | properties.exact_property.every_object | 9054 | 18.03 | 0.002 | faster |
| props-1k (1000 walls) | properties.exact_properties.every_object | 9204 | 47.19 | 0.005 | faster |
| props-1k (1000 walls) | properties.exact_property.per_call.100 | 935 | 93.67 | 0.100 | faster |
| props-100k (100000 walls) | properties.exact_property.per_call.100 | 113310 | 17405 | 0.154 | faster |
| props-10k (10000 walls) | properties.exact_property.per_call.100 | 10696 | 1140 | 0.107 | faster |

After #352, the rest of the pooled table:

| workload | bench | median ms | IQR ms | run medians ms | heap retained MB | heap peak MB |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| props-1k | `index.build` | 1.03 | 1.02..1.04 | 1.03..1.04 | 0.16 | 0.19 |
| props-10k | `index.build` | 12.54 | 12.47..12.61 | 12.48..12.60 | 1.34 | 1.60 |
| props-10k | `exact_properties.every_object` | 495 | 489..498 | 489..498 | 9.77 | 11.10 |
| props-100k | `index.build` | 207 | 193..219 | 190..221 | 11.30 | 13.37 |
| props-100k | `exact_properties.every_object` | 4,945 | 4,543..5,057 | 4,547..5,245 | 97.66 | 108.96 |

### Reading the numbers

- **Linear after, quadratic before.** One property for every wall: after,
  18 ms -> 195 ms -> 2,017 ms for 10^3 -> 10^4 -> 10^5 walls (x10.8, x10.3);
  before, 9.1 s -> 814 s for 10^3 -> 10^4 (x90), and about 31 hours
  extrapolated for 10^5 from the measured per-call cost (1.13 s per wall x
  100,000). Every property of every wall scales the same way after
  (47 ms -> 495 ms -> 4.9 s).
- **The per-call path is still linear in the file**, as it must be: a
  free function validates every relationship. It is 6.5-10x cheaper than
  before because `is_a`, `supertypes` and `attributes` no longer rebuild
  their chains (`per_call.100`: x0.10 at 10^3 and 10^4 walls, x0.15 at
  10^5), but 100 calls on the 10^5 model still take 17 s. Loops belong on
  the index.
- **The index is small and cheap.** Building it costs about a tenth of
  resolving one property for every object (207 ms at 10^5 walls, 11 MB
  retained: object ids and their set ids).

## Property sets through the bindings (#358)

Every wall's property sets through the binding core
(`crates/openbim-ifc-binding-core/benches/property_sets`, see the
[README](README.md#property-sets-through-the-bindings)), on the #352
workload: before, one `IfcModel::property_sets` call per wall, which is
what every host loop (`propertySets`, `property_sets`, `Entity.psets`, the
C call, `PropertySets`) had to do; after, one
`IfcModel::property_sets_many` call. Both paths are in the same build, and
the bench checks that they give the same answers before it times either.

**Quiet-window measurement.** Each run started with the 1-minute load
below 3 and ended below 4, as `run-baseline.sh` gates it. Two other agents
were building on the machine during the session, and the gate held the
runs until it was quiet. One `property_sets.every_object` attempt at
`props-10k` ended at 5.86, was discarded and repeated.

### Environment

- date: 2026-10-08, 14:31-14:55 UTC
- machine: Intel Xeon w7-3565X, 20 cores, 63 GiB RAM, shared VM; pinned
  with `taskset -c 12-19` (8 logical CPUs)
- OS: Debian GNU/Linux 13 (trixie), kernel 6.12.105+deb13-cloud-amd64,
  glibc malloc
- toolchain: rustc 1.88.0 (6b00bc388 2025-06-23); `cargo bench` profile
  (opt-level 3, thin LTO, 1 codegen unit)
- commit: 489d4398 (the run script reports it dirty: only these notes
  were uncommitted)
- plans:
  - `property_sets_many`: 3 warm-up + 20 samples, `props-100k` 2 + 10;
  - `property_sets.every_object`: 1 + 5 at `props-1k`, one sample at
    `props-10k`;
  - `per_call.100`: 1 + 5, `props-100k` 0 + 3;
  - 3 processes a side, except the single runs at `props-10k`
    (`every_object`) and `props-100k` (`per_call.100`).
- loads (1 min, before and after each process): 2.12 to 2.74, every run
  below the gate

### Results

Medians in milliseconds. The bench asserts that both paths give the same
answers for the sampled walls (`every_object`: every wall).

| workload | before: `property_sets` per wall | after: `property_sets_many` | after/before |
| --- | ---: | ---: | ---: |
| props-1k (1,000 walls) | 780 | 41.15 | 0.053 |
| props-10k (10,000 walls) | 94,412 (1 sample) | 446 | 0.0047 |
| props-100k (100,000 walls) | ~22,700,000 (extrapolated, ~6.3 h) | 4,864 | ~0.0002 |

| workload | bench | median ms | IQR ms | run medians ms | heap retained MB | heap peak MB |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| props-1k | `property_sets_many.every_object` | 41.15 | 40.74..41.76 | 40.85..41.47 | 3.72 | 3.88 |
| props-10k | `property_sets_many.every_object` | 446 | 442..488 | 441..496 | 37.17 | 38.51 |
| props-100k | `property_sets_many.every_object` | 4,864 | 4,840..4,898 | 4,834..4,920 | 371.74 | 383.04 |
| props-1k | `property_sets.per_call.100` | 83.63 | 82.56..85.98 | 81.61..84.39 | | |
| props-10k | `property_sets.per_call.100` | 1,199 | 1,191..1,204 | 1,190..1,201 | | |
| props-100k | `property_sets.per_call.100` | 22,704 | 22,666..22,908 | 22,704 (1 run) | | |

### Reading the numbers

- **Linear after, quadratic before.**
  - The batch scales 41 ms, then 446 ms, then 4.9 s for 10^3, 10^4 and
    10^5 walls (x10.8, x10.9).
  - The per-wall loop takes 780 ms at 10^3 walls and 94 s at 10^4
    (x121).
  - At 10^5 walls the per-wall loop is extrapolated, not run: 227 ms per
    call (`per_call.100` at 10^5) times 100,000 walls is about 6.3 hours.
- **What one call costs.** One per-object call validates every property
  relationship in the file. That is 0.84 ms, 12 ms and 227 ms per call at
  the three scales, which grows with the file and not with the object. The
  batch pays for the validation once, inside the call.
- **Memory is the records.** The batch holds every answer as owned records
  until it returns: 372 MB retained at 10^5 walls, with 3.7 property sets
  per wall on average. A host that wants less at once can pass the ids in
  chunks and still gets linear time, because each chunk is one pass.

## Cross-backend geometry comparison (#31)

A sample run of `crates/ifc-geometry/examples/backend_compare` (see the
[README](README.md#cross-backend-geometry-comparison)): the reference
backend (`scalar-compile`) against `polygon-extruder`, the straight-edged
`MeshCompiler` the example defines. It is recorded to show what the output
looks like and what the two backends agree on. **It is not a cross-kernel
performance claim.** `polygon-extruder` refuses curves, booleans and sweeps,
so on most fixtures it does less work. Even where both mesh the same
products, a ratio describes these two programs on these files.

### Environment

- date: 2026-10-09, 10:22:51-10:22:52 UTC (three processes back to back)
- machine: Intel Xeon w7-3565X, 20 cores, 63 GiB RAM, shared VM; pinned
  with `taskset -c 12-19`; the harness calls each backend from one thread
- OS: Debian GNU/Linux 13 (trixie), kernel 6.12.105+deb13-cloud-amd64,
  glibc malloc
- toolchain: rustc 1.88.0 (6b00bc388 2025-06-23); workspace release profile
  (opt-level 3, thin LTO, 1 codegen unit)
- commit: the #31 branch at 09272670, code identical (only comments changed
  since the build)
- plan: `--iterations 20`, the first pass reported on its own; 3 processes
- load (1 min): 2.91 before the first process and after the last; another
  agent's builds had kept it at 8-11 minutes earlier, and the run waited
  for it to fall below 3

### Results

The first process, unedited. The other two have the same sizes, coverage
and agreement. Their medians are within 0.04 ms of these, except
`shared_point_faceted_brep.ifc` (reference 5.23-5.64 ms, polygon-extruder
1.84-2.05 ms) and `issue_1155_halfspace_flyaway.ifc` (reference
10.46-10.81 ms).

| fixture | backend | products | meshed | refused | no body | vertices | triangles | first pass (ms) | median of 20 (ms) | min..max (ms) |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| issue_098_wall_W.ifc | `scalar-compile` | 15 | 15 | 0 | 0 | 610 | 1124 | 1.133 | 0.679 | 0.626..0.800 |
| issue_098_wall_W.ifc | `polygon-extruder` | 15 | 15 | 0 | 0 | 610 | 1124 | 0.294 | 0.238 | 0.229..0.251 |
| issue_1985_scaled_kinds.ifc | `scalar-compile` | 5 | 5 | 0 | 0 | 252 | 492 | 0.384 | 0.211 | 0.206..0.235 |
| issue_1985_scaled_kinds.ifc | `polygon-extruder` | 5 | 1 | 4 | 0 | 8 | 12 | 0.028 | 0.020 | 0.019..0.027 |
| issue_2019_wall_two_overlapping_openings.ifc | `scalar-compile` | 4 | 4 | 0 | 0 | 32 | 48 | 0.022 | 0.015 | 0.015..0.017 |
| issue_2019_wall_two_overlapping_openings.ifc | `polygon-extruder` | 4 | 4 | 0 | 0 | 32 | 48 | 0.013 | 0.010 | 0.010..0.016 |
| mapped_instances_multi_item.ifc | `scalar-compile` | 4 | 4 | 0 | 0 | 64 | 96 | 0.041 | 0.032 | 0.032..0.033 |
| mapped_instances_multi_item.ifc | `polygon-extruder` | 4 | 4 | 0 | 0 | 64 | 96 | 0.020 | 0.018 | 0.017..0.022 |
| mapped_instances_nested.ifc | `scalar-compile` | 3 | 3 | 0 | 0 | 24 | 36 | 0.026 | 0.021 | 0.021..0.022 |
| mapped_instances_nested.ifc | `polygon-extruder` | 3 | 3 | 0 | 0 | 24 | 36 | 0.014 | 0.012 | 0.012..0.018 |
| nested_mapped_item.ifc | `scalar-compile` | 1 | 1 | 0 | 0 | 16 | 24 | 0.015 | 0.011 | 0.010..0.013 |
| nested_mapped_item.ifc | `polygon-extruder` | 1 | 1 | 0 | 0 | 16 | 24 | 0.006 | 0.005 | 0.005..0.006 |
| mapped_instances_indexed_colour.ifc | `scalar-compile` | 2 | 2 | 0 | 0 | 16 | 10 | 0.037 | 0.011 | 0.010..0.021 |
| mapped_instances_indexed_colour.ifc | `polygon-extruder` | 2 | 2 | 0 | 0 | 16 | 10 | 0.010 | 0.007 | 0.007..0.008 |
| bath_csg_solid.ifc | `scalar-compile` | 1 | 1 | 0 | 0 | 80 | 156 | 0.561 | 0.462 | 0.436..0.484 |
| bath_csg_solid.ifc | `polygon-extruder` | 1 | 0 | 1 | 0 | 0 | 0 | 0.009 | 0.003 | 0.003..0.005 |
| issue_1155_halfspace_flyaway.ifc | `scalar-compile` | 1 | 1 | 0 | 0 | 1552 | 3104 | 11.089 | 10.779 | 10.183..12.553 |
| issue_1155_halfspace_flyaway.ifc | `polygon-extruder` | 1 | 0 | 1 | 0 | 0 | 0 | 0.024 | 0.004 | 0.004..0.007 |
| swept_disk_composite_arc_crankbar.ifc | `scalar-compile` | 1 | 1 | 0 | 0 | 112 | 220 | 0.164 | 0.101 | 0.099..0.120 |
| swept_disk_composite_arc_crankbar.ifc | `polygon-extruder` | 1 | 0 | 1 | 0 | 0 | 0 | 0.009 | 0.007 | 0.007..0.008 |
| shared_point_faceted_brep.ifc | `scalar-compile` | 12 | 12 | 0 | 0 | 2352 | 4056 | 5.276 | 5.231 | 5.163..5.347 |
| shared_point_faceted_brep.ifc | `polygon-extruder` | 12 | 12 | 0 | 0 | 2352 | 4056 | 1.950 | 2.049 | 1.891..2.159 |
| meshing_coverage.ifc | `scalar-compile` | 9 | 8 | 1 | 0 | 208 | 382 | 0.367 | 0.224 | 0.206..0.269 |
| meshing_coverage.ifc | `polygon-extruder` | 9 | 5 | 4 | 0 | 52 | 86 | 0.062 | 0.040 | 0.038..0.048 |
| indexed_profile_boundaries.ifc | `scalar-compile` | 7 | 7 | 0 | 0 | 816 | 1608 | 0.329 | 0.275 | 0.270..0.309 |
| indexed_profile_boundaries.ifc | `polygon-extruder` | 7 | 2 | 5 | 0 | 16 | 24 | 0.023 | 0.018 | 0.017..0.026 |

Agreement: 49 products meshed by both backends, 49 agree within
`1e-6 * max(|a|, |b|, 1)` on signed volume, area and every bounding-box
coordinate, 0 divergent metrics.

### Reading the numbers

The agreement and coverage findings are the durable part.
They are the same in the debug run the gate makes.

- **Agreement.** Wherever both backends mesh a product, they agree on
  volume, area and bounds, and their vertex and triangle counts are equal
  too. That covers extrusions with and without holes, mapped and nested
  instances, triangulated face sets and twelve shared-point faceted B-reps.
- **One construct the two read differently.** `meshing_coverage.ifc` #229
  (`surface-model-bowtie-cap`, kernel#171) has a face whose loop is a
  zero-area bowtie. The reference meshes it (8 triangles).
  `polygon-extruder` refuses it as `Degenerate("face encloses no area")`.
  Whether that face means anything is a question about the file, so this is
  listed as a coverage difference, not a speed detail.
- **Refused by both.** `meshing_coverage.ifc` #144: lowering refuses its
  collapsed `IfcPolyLoop` before either backend runs.
- **Coverage.** `polygon-extruder` refuses 15 products the reference
  meshes, each with `UnsupportedInput` naming the construct: circle
  profiles, curved contour segments, swept disks and booleans.
- **Time.** On the rows where `meshed` is equal, the example kernel is
  faster. It handles only straight-edged input and nothing more general.
  Read that as the cost of generality in the reference on such input, not
  as a ranking of kernels.

## Authoring (#587)

Checked authoring batches against model size, before and after the model
keeps its reverse and GlobalId indexes and the planner reads them (ADR 0023).
Harness: `crates/openbim-ifc/benches/authoring`, method in
[`README.md`](README.md#authoring). A wall is ten operations creating thirteen
entities; `author-10k` is 10,000 walls (130,022 entities), `author-100k`
1,300,022.

**Not a quiet-window measurement.** The machine is shared and was busy: the
load gate was off (`PROVISIONAL=1`) and the 1-minute load at the start of the
runs was 7.2 to 36.4 for the first `before` batch runs, and 5.6 to 12.4 for
the other `before` runs and 3.9 to 7.8 for every `after` run. The `before`
batch numbers are the ones most likely to be slow because of it; the ratios
are large enough that this does not change a verdict.

### Environment

- date: 2026-10-28, 21:17-22:10 UTC
- machine: Intel Xeon w7-3565X, shared VM, 173 GiB RAM; `taskset -c 12-19`
- OS: Debian GNU/Linux 13 (trixie), kernel 6.12.113+deb13-cloud-amd64
- toolchain: rustc 1.99.1 (58cf8f9c3 2026-10-13); `cargo bench` profile
  (opt-level 3, thin LTO, 1 codegen unit)
- **before**: `52755cbb` (the bench commit, before any change to the model or
  the planner); the bench files of the final tree were copied in for the
  `one_wall` and `typed_walls` rows, which the script reports as dirty
- **after**: the branch tip at the time, whose code is that of `c6a0afe5` (the
  run script recorded its parent as it had been rebased since)
- plans: 3 processes a side, `batch.walls`, `undo.batch`, `typed_walls`
  1 warm-up + 5 samples, `one_wall` 2 + 15, `index.build` 2 + 10
- commands: `PACKAGE=openbim-ifc BENCH=authoring FEATURES=authoring,ifc4x3
  PROVISIONAL=1 RUNS=3 SCALES=... BENCH_ARGS="--bench-only ..."
  benchmarks/run-baseline.sh`

### Results

Median over every sample of the three processes; `benchmarks/baseline.py
compare` calls every row below faster (the pooled interquartile ranges and
the run medians separate).

| bench | scale | before | after | after / before |
| --- | --- | ---: | ---: | ---: |
| `one_wall.into_n` | 1,000 walls | 1.93 ms | 0.059 ms | 0.03 |
| | 10,000 walls | 41.1 ms | 0.054 ms | 0.001 |
| | 100,000 walls | 727 ms | 0.062 ms | 0.0001 |
| `batch.walls` | 1,000 walls | 266 ms | 64.5 ms | 0.24 |
| | 10,000 walls | 48.2 s | 0.763 s | 0.016 |
| | 100,000 walls | not run (about 80 min, 100 times the 10,000 case) | 9.49 s | |
| `undo.batch` | 1,000 walls | 30.9 ms | 4.97 ms | 0.16 |
| | 10,000 walls | 2.66 s | 123 ms | 0.046 |
| | 100,000 walls | not run | 2.24 s | |
| `batch.typed_walls` | 1,000 walls | 226 ms | 10.8 ms | 0.05 |
| | 10,000 walls | 30.1 s | 118 ms | 0.004 |
| | 100,000 walls | not run | 1.38 s | |

The `after` runs scale with the work: `one_wall` is flat from 1,000 to
100,000 walls (100,000 over 1,000: 1.05); `batch.walls` takes 12.4 times as
long for ten times the walls; `undo.batch` 18.2 times (per step, one step an
entity the batch created: 0.38 microseconds at 1,000 walls, 0.95 at 10,000 and
1.7 at 100,000, at 600 MB of heap; the growth is memory traffic, not a term in
the batch size).

Heap retained by `batch.walls`: 5.5 MB (1,000 walls), 60.6 MB (10,000),
583 MB (100,000); before, 4.0 MB and 46.9 MB at 1,000 and 10,000. The
difference is the indexes the batch's model now keeps. Measured once more
on the final tree, the same batch and then `drop_derived_indexes`: 63.5 MB
before and 49.2 MB after at 10,000 walls, 612 MB and 448 MB at 100,000. The
indexes a batch grows retain 14 MB (110 bytes an entity) and 163 MB (126
bytes an entity); built in one go, as in the table below, they take 40 bytes
an entity. The difference is the slack of tables that grew insert by insert.

The one-off cost of building the indexes, `index.build` (the first
`reverse_index` and `global_id_candidates` of a model):

| scale | entities | median | heap retained |
| --- | ---: | ---: | ---: |
| 1,000 walls | 13,022 | 2.5 ms | 0.49 MB |
| 10,000 walls | 130,022 | 57 ms | 5.2 MB |
| 100,000 walls | 1,300,022 | 1.10 s | 50 MB |

The model of N walls for `one_wall` is replicated from one authored wall
(the README explains why); up to 1,000 walls the harness checks it against
authored walls.

### Partial edits (#598, #599, #601)

Edits that touch part of a large model, before and after batch removal is one
pass and an append looks equal entities up by hash. Rows of
`crates/openbim-ifc/benches/authoring/edits.rs`; the model already keeps its
indexes.

**Not a quiet-window measurement.** The machine is shared; the 1-minute load was
4.8 to 18 during the runs. One process a side, so these are not the pooled runs
of the tables above; the ratios are far outside that noise.

- date: 2026-12-24, machine and toolchain as above, kernel
  6.12.117+deb13-cloud-amd64; `taskset -c 12-19`
- **before**: `568bc97c` with the bench files of this change copied in;
  **after**: this change
- plan: 1 warm-up + 5 samples; the 100,000-wall `before` rows 2 samples and no
  warm-up
- command: `cargo bench -p openbim-ifc --features authoring,ifc4x3,properties
  --bench authoring -- --scale ... --bench-only ... --warmup 1 --samples 5`

| bench | scale | before | after | after / before |
| --- | --- | ---: | ---: | ---: |
| `remove.tenth` | 1,000 walls | 6.55 ms | 1.38 ms | 0.21 |
| | 10,000 walls | 580 ms | 25.1 ms | 0.043 |
| | 100,000 walls | 83.2 s | 360 ms | 0.0043 |
| `undo.remove` | 1,000 walls | 2.12 ms | 0.70 ms | 0.33 |
| | 10,000 walls | 188 ms | 7.65 ms | 0.041 |
| | 100,000 walls | not run | 118 ms | |
| `append.into_n` | 1,000 materials | 72.8 ms | 2.87 ms | 0.039 |
| | 10,000 materials | 1.16 s | 6.30 ms | 0.0054 |
| | 100,000 materials | 16.5 s | 41.0 ms | 0.0025 |
| `property_edit.into_n` | 1,000 walls | 1.07 ms | 0.76 ms | 0.71 |
| | 10,000 walls | 21.4 ms | 10.3 ms | 0.48 |
| | 100,000 walls | 261 ms | 180 ms | 0.69 |

The target for `remove.tenth` was linear in the entities removed: at most 5
microseconds each at every scale. It takes 1.1, 1.9 and 2.8 microseconds
(1,300, 13,000 and 130,000 entities). An append pays one hash of the target's
entities of the types it asks about, 0.4 microseconds each, and then the
entities it copies. A property edit is still linear in the model: exact
property reads validate every property relationship of the file (#598).

### Preview (#595)

`Model::preview` against the clone it replaces: one wall authored into a
model of N walls, looked at and dropped. Harness: `authoring.preview.one_wall`
(the preview) and `authoring.preview.clone` (`Model::clone` and the same
`apply_authoring`) in `crates/openbim-ifc/benches/authoring`.

**Not a quiet-window measurement.** The machine is shared and was busy: the
1-minute load was 41 before and 39 after the run, with the load gate left at
its default for a single process and no CPU pinning. The ratio is large enough
that this does not change the verdict.

- date: 2026-10-29
- machine: Intel Xeon w7-3565X, shared VM, 173 GiB RAM, no pinning
- OS: Debian GNU/Linux 13 (trixie), kernel 6.12.113+deb13-cloud-amd64
- toolchain: rustc 1.99.1; `cargo bench` profile (opt-level 3, thin LTO,
  1 codegen unit)
- plan: one process, 3 warm-up and 20 samples
- command: `cargo bench -p openbim-ifc --features authoring,ifc4x3 --bench
  authoring -- --scale author-1k,author-10k --bench-only
  authoring.preview.one_wall,authoring.preview.clone,authoring.one_wall.into_n`

| bench | 1,000 walls | 10,000 walls |
| --- | ---: | ---: |
| `preview.one_wall` | 0.066 ms | 0.063 ms |
| `preview.clone` | 1.65 ms | 40.7 ms |
| `one_wall.into_n` (recorded apply and undo, for reference) | 0.063 ms | 0.063 ms |

The preview is flat in the model size and costs what the recorded apply of the
same wall costs (the rollback replays the recorded steps); the clone grows
with the model, 25 times the preview at 1,000 walls and 650 times at 10,000.

## Meshing a subset (#608)

`product_meshes` of one wall in a model of N walls, before and after the
style, material and aspect lookups read the referrers of what they are asked
about (ADR 0023, amendment). Harness: `crates/openbim-ifc/benches/mesh_subset`,
method in [`README.md`](README.md#meshing-a-subset-608). The model keeps its
reverse index; `one_wall_material` adds one coloured material and one
`IfcRelAssociatesMaterial` per wall.

**Not a quiet-window measurement.** The machine is shared and was busy: the
load gate was off (`PROVISIONAL=1`) and the 1-minute load at the start of the
runs was 5.7 to 9.5. The ratios are large enough that this does not change a
verdict.

- date: 2026-10-29
- machine: Intel Xeon w7-3565X, shared VM, 173 GiB RAM; `taskset -c 12-19`
- OS: Debian GNU/Linux 13 (trixie), kernel 6.12.113+deb13-cloud-amd64
- toolchain: rustc 1.99.1 (58cf8f9c3 2026-10-13); `cargo bench` profile
  (opt-level 3, thin LTO, 1 codegen unit)
- **before**: `e493055c` (the bench commit, the code of `f7f55d83`), built in a
  separate worktree
- **after**: the tip of `perf/608` with the material cache (JSON re-run in
  the same way)
- plan: 3 processes a side, 3 warm-up and 20 samples each
- command: `PACKAGE=openbim-ifc BENCH=mesh_subset
  FEATURES=authoring,ifc4x3,mesh PROVISIONAL=1 RUNS=3
  SCALES="mesh-1k mesh-10k mesh-50k" benchmarks/run-baseline.sh`

| bench | scale | before | after | after / before |
| --- | --- | ---: | ---: | ---: |
| `subset.one_wall` | 1,000 walls | 1.27 ms | 0.0092 ms | 0.007 |
| | 10,000 walls | 18.3 ms | 0.0097 ms | 0.001 |
| | 50,000 walls | 152 ms | 0.0089 ms | 0.0001 |
| `subset.one_wall_material` | 1,000 walls | 1.61 ms | 0.0124 ms | 0.008 |
| | 10,000 walls | 20.5 ms | 0.0131 ms | 0.001 |
| | 50,000 walls | 177 ms | 0.0129 ms | 0.0001 |
| `preview.one_wall` | 1,000 walls | 1.31 ms | 0.0666 ms | 0.05 |
| | 10,000 walls | 17.6 ms | 0.0758 ms | 0.004 |
| | 50,000 walls | 144 ms | 0.0694 ms | 0.0005 |

`benchmarks/baseline.py compare` calls every row faster. Before, each row
grew with the model (50,000 over 1,000 walls: 120 for `subset.one_wall`, 110
for `one_wall_material`, 110 for `preview.one_wall`). After, all three are flat
(0.97 to 1.04). The material row needed two more changes: the resolver caches
each material's own colour, and the style index scans the (few) material
definitions instead of the (many) referrers of a material that every wall's
relationship names.

Whole-model `product_colours` with one shared material and one
`IfcRelAssociatesMaterial` per wall (a throwaway profiler, release build,
including the first reverse-index build) is linear: 1,000 walls 2.1 ms, 2,000
4.5 ms, 4,000 10.4 ms, 8,000 21.9 ms. Before the cache and the definition scan,
`one_wall_material` after the first change was 0.0132, 0.0187 and 0.0432 ms
at 1,000, 10,000 and 50,000 walls.

## Material resolution (#609)

`MaterialIndex` against `MaterialView::assigned_material` per call, on a
generated IFC4 model of N walls whose `IfcRelAssociatesMaterial` lists are
shared (every fourth wall) or inherited through `IfcRelDefinesByType` (every
odd wall). Harness: `crates/ifc-material/benches/materials`, method in
[`README.md`](README.md#material-resolution-609). Both sides are the same
build; the per-call rows are the "before" path.

**Not a quiet-window measurement.** The machine is shared and was busy: the
load gate was off (`PROVISIONAL=1`) and the 1-minute load at the start of the
runs was 6.0 to 8.8. The ratios are large enough that this does not change a
verdict; the `every_wall` timings in particular are noisy (IQR up to 30 % at
`mat-10k`). To confirm in a quiet window.

- date: 2026-10-30
- machine: Intel Xeon w7-3565X, shared VM, 173 GiB RAM; `taskset -c 12-19`
- OS: Debian GNU/Linux 13 (trixie), kernel 6.12.113+deb13-cloud-amd64
- toolchain: rustc 1.99.1 (58cf8f9c3 2026-10-13); `cargo bench` profile
  (opt-level 3, thin LTO, 1 codegen unit)
- commit: the one that adds the four-class sample (`per_call.100` is 25 walls each of own-association, shared-list, type-inherited and duplicated-association walls, spread over the model)
- plan: 3 processes, 3 warm-up and 20 samples each; medians of the pooled runs
- command: `PACKAGE=ifc-material BENCH=materials PROVISIONAL=1 RUNS=3
  SCALES="mat-1k mat-10k mat-100k" taskset -c 12-19 benchmarks/run-baseline.sh`

Cost per wall, in microseconds (`index.every_wall` is the row over N walls,
`per_call.100` the row over its 100 walls):

| row | 1,000 walls | 10,000 walls | 100,000 walls | 100,000 / 1,000 |
| --- | ---: | ---: | ---: | ---: |
| `index.every_wall` | 1.03 | 1.01 | 1.49 | 1.4 |
| `index.every_wall.indexed` | 0.93 | 0.87 | 1.43 | 1.5 |
| `per_call.100` | 9.69 | 119 | 3,100 | 320 |
| `per_call.100.indexed` | 1.13 | 1.24 | 2.97 | 2.6 |

The criterion: per-wall `index.every_wall` from 1,000 to 100,000 walls is
1.4 times (1.5 indexed), below the 2 it is held to. `material.index.build`
alone takes 0.109, 1.40 and 22.3 ms at 1,000, 10,000 and 100,000 walls: 13
and 16 times for ten times the entities at each step, so the build is
superlinear at both steps. That was measured under load; confirm in a quiet
window.

Resolving every wall at 100,000 walls takes 149 ms through the index. The
per-call path costs 3.1 ms per wall there, so a loop over every wall would
take about 310 s (extrapolated from `per_call.100`, not run). The per-call
cost grows with the model without a reverse index (320 times from 1,000 to
100,000 walls). With one it grows much less (2.6 times) but is not flat on
this sample, which includes walls in the long shared lists.

## Layers of an extrusion (#707)

`material_layer_meshes` of one four-layer wall, before and after
`lower_product_layers` states the layers of a single extrusion as extrusions
instead of cutting the Body by half-spaces. `ClippedWall` is a boolean result
and is still cut by booleans: the control. Harness:
`crates/openbim-ifc/benches/mesh_subset`, on the committed fixture
`synthetic-layers/material_layers.ifc`.

**Not a quiet-window measurement.** The machine is shared and was busy: the
1-minute load was 33 to 34. The ratio is large enough that this does not change
the verdict.

- date: 2026-12-24
- machine: Intel Xeon w7-3565X, shared VM, 173 GiB RAM; `taskset -c 12`
- OS: Debian GNU/Linux 13 (trixie)
- **before**: `d3cb7caf` with this bench copied in; **after**: the tip of
  `work/direct-layers`; separate target directories
- plan: 3 processes a side, alternating, 50 warm-up and 200 samples each;
  medians of the three processes
- command: `cargo bench -p openbim-ifc --features authoring,ifc4,ifc4x3,mesh
  --bench mesh_subset -- --scale mesh-1k --bench-only
  mesh.layers.one_wall,mesh.layers.one_clipped_wall --samples 200 --warmup 50`

| bench | before | after | after / before |
| --- | ---: | ---: | ---: |
| `layers.one_wall` | 0.886 ms | 0.068 ms | 0.08 |
| `layers.one_clipped_wall` | 1.50 ms | 1.51 ms | 1.0 |

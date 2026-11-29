# TL-08 立即重生后的尸爆去重依赖 drain 边界

核查版本为 [main · `6b3e0c6`](https://github.com/magenie33/wfsim/commit/6b3e0c6c3686c8ea3ec617f2558720a54fd17543)。原引擎已复现不同时间戳的去重差异。同刻重生与每具尸体的触发规则需维护者确认。

## 现有程序逻辑

- 普通目标的致死伤害会立即增加 `TargetState::generation`，并在同一 body 位置恢复生命、护盾与 Overguard。径向脉冲之后仍可打到这个处于 `Physical` 的新个体。[target_state.rs（721–754 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/target_state.rs#L721-L754) · [procs.rs（446–469 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/procs.rs#L446-L469)
- 每次 `drain_area_procs` 初始化一个以 body 索引为键的 `exploded` 数组。径向脉冲和即时范围伤害的致死路径都使用这个数组。某索引第一次死亡后标记为已爆炸，其后同一 drain 中该索引的死亡调用会把 Acid Shells 参数过滤掉。下一次 drain 会重新初始化数组。[procs.rs（421–446 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/procs.rs#L421-L446) · [procs.rs（528–547 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/procs.rs#L528-L547) · [procs.rs（627–635 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/procs.rs#L627-L635)
- `on_death` 收到 Acid Shells 参数时会生成对应尸爆。Blast 异常层的死亡爆炸另有分支，本问题的去重标记直接控制的是 Acid Shells。[debuffs.rs（869–933 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/debuffs.rs#L869-L933)

## 反例与预期

在没有其他 DoT 的夹具中，A 和 D 分别在 0.25 s 和 0.75 s 发出能击杀 B 的脉冲，两次脉冲都打不到 C。B 正常立即重生，C 在 B 的 Acid Shells 范围内且有无限生命。令 B 的尸爆不会干扰 A、D 的发射。

| drain 方式 | 预期按每具尸体最多一次 | 当前实现推导 |
| --- | --- | --- |
| 两个脉冲在同一 drain 执行 | B 的第 0、1 世代分别死亡，各触发一次尸爆 | 记两次击杀，只生成第一具尸体的 Acid Shells |
| 两个脉冲分开 drain | 仍为两次击杀、两次尸爆 | 因 `exploded` 已重置，两次死亡均可触发尸爆 |

将两脉冲改为同一时刻可检验重生策略。维护者需明确第二个独立伤害是否能命中新世代。如果允许，独立死亡应按每具尸体的规则处理。如果同刻重生要延后，第二个伤害接收者应遵循同刻规则。不同时间戳依然应分别处理各代可见状态。

## 本地 Rust 验证

复现用例为 [`audit_timeline_tl08_corpse_deduplication`](verification/timeline_probes.rs#L461)。从工作区根目录用以下命令运行。 [运行脚本](verification/run.ps1) · [环境说明](verification/README.md)

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\timeline-issues\verification\run.ps1 -Filter audit_timeline_tl08_corpse_deduplication
```

在平面 x 轴放置 A、B、C、D，坐标分别为 0、2、4、−0.5 m。B 有 50 生命且立即重生，其他目标有无限生命。两次电弧的基准伤害分别为 1,000、100,000，均足以击杀 B。夹具使用 3 m 的 Acid Shells 半径，C 只受 B 的尸爆影响。

实际的两次 B 死亡均发生于各自脉冲的时间。合并分发至 1.25 s 时，B 计两次击杀，C 只记录一条尸爆伤害。先分发至 0.50 s 再继续至 1.25 s 时，B 仍计两次击杀，C 记录两条尸爆伤害。尸爆伤害行所记录的时刻由 drain 边界给出，比较应使用事件数及实际伤害。

## 建议修改方向

- 先明确同刻伤害顺序、新世代可被命中的时点，以及 Acid Shells 的触发单位是否为每具尸体。保留宿主自身合并 tick 与多个独立事件各自的语义。
- 若规则是每具尸体一次，以死亡事件 ID 或 `(body, dead_generation)` 去重。记录死亡前的世代，或由伤害结算结果明确返回被击杀个体。
- 若现有索引用于限制重复连锁，把连锁限制表示为显式规则或可诊断预算。它应对与结算分窗无关的同一个因果事件序列产生一致结果。

## 开发者验收

- 用两个不同时间戳验证同一 B 位置连续死亡，比较宽窗口和分窗的尸爆数、C 的伤害、B 的世代与统计。
- 用相同时间戳测试两个独立脉冲，在规则明确后固定结果。测试涵盖同一死亡事件重复传播、不同世代死亡，以及短连锁的终止条件。

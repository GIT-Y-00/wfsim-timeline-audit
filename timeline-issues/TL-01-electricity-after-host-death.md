# TL-01 电击宿主死亡后仍发出旧世代电弧

核查版本为 [main · `6b3e0c6`](https://github.com/magenie33/wfsim/commit/6b3e0c6c3686c8ea3ec617f2558720a54fd17543)。建议优先级 P1。源码确认了跨目标的提交顺序。下文的简化数值用于隔离调度行为。

## 现有程序逻辑

1. `settle_crowd_ticks` 按 body 索引依次将有到期状态的邻居推进到同一上界。每个 `process_ticks` 在自己的循环中提交宿主伤害、击杀和死亡清理，并为电击或毒气跳伤生成带 `at` 的 `RadialTick`。[ticks.rs（566–588 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/ticks.rs#L566-L588) · [ticks.rs（1151–1186 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/ticks.rs#L1151-L1186) · [ticks.rs（1267–1346 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/ticks.rs#L1267-L1346)
2. `drain_area_procs` 收集各宿主已经生成的脉冲，按时间和宿主索引排序后向邻居施加伤害。排到较早时间的邻居伤害时，较晚的宿主伤害已经提交。脉冲取出后由局部列表持有。[procs.rs（434–506 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/procs.rs#L434-L506)
3. `on_death` 清除宿主的电击层，保留已发射的脉冲和仍存续的毒气层。普通即时重生目标在致死伤害中递增 `generation` 并恢复各防御池。[debuffs.rs（869–879 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/debuffs.rs#L869-L879) · [debuffs.rs（904–953 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/debuffs.rs#L904-L953) · [target_state.rs（721–752 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/target_state.rs#L721-L752)

## 反例与预期

平面阵型放置 A、B、C，位置分别为 0、2、4 m，彼此相邻的两对在 3 m 电击半径内。A 和 C 使用无限生命，B 生命值 100 且立即重生。测试若直接调用 `settle_crowd_ticks`，另设远离三者的空闲主目标。两次 tick 已排期，关闭头部电弧随机性和无关触发。[procs.rs（669–675 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/procs.rs#L669-L675)

| 事件 | 应有结果 | 当前批处理推导 |
| --- | --- | --- |
| 0.25 s，A 的电弧以 200 有效伤害击杀 B | B 死亡一次，旧电击清除 | A 的脉冲先进入待分发列表 |
| 0.75 s，B 的原定电击跳伤为 50 | 旧世代事件失效，C 无电击伤害 | B 先完成自身跳伤并生成脉冲。随后才分发 0.25 s 的 A→B，最后 C 受到 50 电击伤害 |
| 将 B 的原定跳伤改为 150，其满血仍为 100 | B 仍只死亡一次，C 无电击伤害 | B 的 0.75 s 自身跳伤先击杀第 0 世代。A 的 0.25 s 电弧再击杀已重生的第 1 世代。C 受到旧 B 的电弧 |

两次事件严格错开。把窗口从一次推进到 1.0 s 改为先推进到 0.5 s 并分发，再推进到 1.0 s，B 会在旧跳伤入队前被清理。独立顺序模型验证了上述顺序和窗口差异。

## 本地 Rust 验证

复现用例为 [`audit_timeline_tl01_electricity_window`](verification/electricity_window.rs#L192)。从工作区根目录用以下命令运行。 [运行脚本](verification/run.ps1) · [环境说明](verification/README.md)

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\timeline-issues\verification\run.ps1 -Filter audit_timeline_tl01_electricity_window
```

同一夹具还提供[修复行为的回归测试](verification/electricity_window.rs#L200)，筛选名为 `earlier_radial_kill_cancels_later_electric_tick_independent_of_window`，在审计提交上应因宽、窄窗口结果不同而失败。

使用上文的回归测试比较两种推进方式。B 的最大生命为 100,000。通过 `settle_procs` 分别在 0.25 s 和 0.75 s 施加 A、B 的电击，`mb_live` 分别为 4,000 和 10。正常结算两次初始跳伤，确保准备阶段无击杀。将 B 当前生命值降到 100，从 1.0 s 开始比较。此时 A 和 B 的后续跳伤分别排在 1.25 s 和 1.75 s。测试在最终一致性断言处失败，实测如下。

| 推进上界 | 战斗统计击杀数 | C 记录到的电击时刻 |
| --- | ---: | --- |
| 直接到 2.0 s | 1 | 1.75 s |
| 先到 1.5 s，再到 2.0 s | 1 | 无 |

同次测试运行中，该模块的 39 个已有测试通过。上表确认旧电弧泄漏和分窗差异。两次击杀的数值变体来自独立顺序模型。

## 建议修改方向

- 让各 body 的局部 DoT 队列公开下一到期时间，由全场选择最早事件。提交一次跳伤后，在同一时间处理所发射的电弧、伤害和死亡，再推进到后续事件。
- 以宿主世代校验尚未执行的宿主绑定 tick。已经合法发射的脉冲应继续结算。毒气云应按自身到期时间存续。
- 保留单体队列和空闲目标的快速路径。调度层记录被唤醒或失效的 body，减少每次事件对全场的扫描。

## 开发者验收

- 使用两次真实电击施加建立错开的后续时钟，清空准备阶段记录后比较宽窗口与窄窗口。断言 B 击杀数、B 的世代和 C 的电击事件一致。另将 B 的后续跳伤设为足以击杀自身以覆盖额外击杀。
- 交换 A、B 的 body 索引并维持位置和时间。另将 B 的时钟改为早于 A，确认 C 仍收到合法的死亡前电弧。
- 保留原有测试对直接击杀、电击停止、毒气存续及邻居状态计数隔离的覆盖。[tests/formation_and_spread.rs（1912–1983 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/tests/formation_and_spread.rs#L1912-L1983) · [tests/formation_and_spread.rs（2102–2225 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/tests/formation_and_spread.rs#L2102-L2225)

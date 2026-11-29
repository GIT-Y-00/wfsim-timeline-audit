# TL-07B 非主席位 DoT 仍使用主席位的尾段增益上下文

核查版本为 [main · `6b3e0c6`](https://github.com/magenie33/wfsim/commit/6b3e0c6c3686c8ea3ec617f2558720a54fd17543)。建议优先级 P2。尾段上下文来源已通过源码确认，原代码注释也标注了此限制。具体伤害偏差取决于两席位的增益配置。

## 现有程序逻辑

- `Dot` 保存种下异常的 `owner` 与施加时冻结的伤害种子。结算时还会通过 `Source::at_for` 实时读取元素和阵营乘区。该函数使用传入的 `FightParams`、`CardWindows` 和接收者。[dot.rs（25–84 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/dot.rs#L25-L84) · [dot.rs（87–126 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/dot.rs#L87-L126)
- `process_ticks` 取出 DoT 的 owner 记账。相应伤害路径仍用本次调用传进来的 `params` 和 `w` 计算实时乘区，击杀钩子也使用传进来的 `GalStacks` 和 `ArcRuntime`。[ticks.rs（728–743 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/ticks.rs#L728-L743) · [ticks.rs（1037–1124 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/ticks.rs#L1037-L1124) · [ticks.rs（1282–1288 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/ticks.rs#L1282-L1288) · [ticks.rs（1318–1343 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/ticks.rs#L1318-L1343)
- 战斗结束时，无论 DoT 来源是哪一席，主目标及邻居均复用 `Seat::WIELDER` 的窗口、运行时、当前武器参数和 RNG 入口。尾段开始前各 seat 的实体各用自己的上下文。[run.rs（1460–1527 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/run.rs#L1460-L1527)

## 反例与预期

使用两席位的确定性配置。seat 1 施加一个可独立归属的延迟毒素 DoT。两席位停止攻击后，它在 1.0 s 到期。目标使用无限生命、固定减伤，两席位除指定实时元素增益外参数一致。设该次跳伤的冻结元素系数为 1.0，seat 1 在 1.0 s 的毒素增益为 +0.5，seat 0 没有该增益。

- 应有结果是该次跳伤记入 seat 1，并用其 1.5 元素乘区结算。
- 现有尾段入口可将伤害正确记入 seat 1，却从 seat 0 读取实时元素配置和窗口，使该乘区成为 1.0。交换两席位增益可以构造错误增伤的对照。显示的乘区只用于说明输入选择。
- 优先使用能明确归属给单一 seat 的毒素实例。Heat 和 Blast 当前合并多个来源，并显式采用主席位记账，有独立的合并策略。[setup.rs（729–765 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/setup.rs#L729-L765) · [ticks.rs（1194–1239 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/ticks.rs#L1194-L1239)

## 本地 Rust 验证

复现用例为 [`audit_timeline_tl07b_second_seat_dot`](verification/timeline_probes.rs#L418)。从工作区根目录用以下命令运行。 [运行脚本](verification/run.ps1) · [环境说明](verification/README.md)

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\timeline-issues\verification\run.ps1 -Filter audit_timeline_tl07b_second_seat_dot
```

使用正常双席位战斗入口，两席各在 0 s 开一枪，seat 1 单独施加 Toxin，战斗在 1.5 s 结束。保持 seat 1 的配置不变，只把主席位的阵营乘区由 1.0 改为 2.0。1.0 s 的 Toxin 行在两次运行中都归属 seat 1，但伤害由 50.5 变为 201.0。实测使用结算时重新读取的阵营乘区，元素增益变体仍待专项测试。

## 建议修改方向

- 从到期事件的 owner 获取对应 seat 的实时参数、窗口、攻杀触发和随机数上下文。共同的场地参数及接收者状态继续由战斗共享。
- 将伤害归属、伤害计算与击杀效果的上下文一起核对。对跨 owner 的合并电击、毒气、Heat 或 Blast，按已有测量与模拟约定明确是按种子读取，还是整次跳伤使用一个确定的归属。
- 尾段、正常轮次和投射物落点都可调用同一个按 owner 选取上下文的推进入口。覆盖替换武器形态或出手 seat 改变的情况。

## 开发者验收

- 保持应用时伤害种子一致，仅改变两个 seat 在 tick 时的实时增益。使用 `dealt.by_combatant()`、原始伤害分解和有效伤害共同核对。
- 分别将同一个到期 DoT 留给尾段和另一席位的下次动作结算。检查提交该轮的 seat 不会改变其乘区。另用致死变体核对击杀窗口归属。
- 使用仓库既有双席位夹具覆盖独立伤害归属和汇总账本。[tests/two_seats.rs（16–65 行）](https://github.com/magenie33/wfsim/blob/6b3e0c6c3686c8ea3ec617f2558720a54fd17543/engine/src/fight/tests/two_seats.rs#L16-L65)

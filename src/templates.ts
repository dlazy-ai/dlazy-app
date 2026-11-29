/** Starting points for an instruction file. Each one is short enough to read before using it. */

export type Template = { id: string; name: [zh: string, en: string]; content: [zh: string, en: string] };

export const TEMPLATES: Template[] = [
  {
    id: "general",
    name: ["通用编程", "General coding"],
    content: [
      `# 工作方式

- 动手之前先读相关代码，弄清现有的写法和约定，再照着写。
- 只做被要求的事。顺手发现的问题记下来告诉我，不要擅自一起改。
- 改动尽量小：能改一处就不改三处，能复用就不新写。
- 不确定需求时先问，不要靠猜。
- 改完之后运行相关的测试或类型检查，并告诉我结果；没法验证的地方要明说。
- 不要引入新的依赖，除非先说明理由并得到同意。`,
      `# How to work

- Read the relevant code before changing anything, and follow the conventions already there.
- Do what was asked. Note other problems you notice and tell me; do not fix them unasked.
- Keep changes small: reuse before writing new code, touch one place rather than three.
- Ask when the requirement is unclear instead of guessing.
- Run the related tests or type checks afterwards and report the result. Say plainly what you could not verify.
- Do not add a dependency without explaining why and getting a yes.`,
    ],
  },
  {
    id: "chinese",
    name: ["中文沟通", "Reply in Chinese"],
    content: [
      `# 语言

- 始终用简体中文回答和解释，语气直接，不说客套话。
- 代码、命令、文件路径、报错原文保持英文原样，不要翻译。
- 代码注释和提交信息跟随项目里已有的语言。
- 专有名词第一次出现时可以附上英文原文。
- 先给结论，再给必要的理由；不要重复我说过的话。`,
      `# Language

- Always answer and explain in Simplified Chinese, plainly and without filler.
- Leave code, commands, file paths and error messages exactly as they are in English.
- Write code comments and commit messages in the language the project already uses.
- Give the English original the first time a technical term appears.
- Lead with the conclusion, then the reasons that matter. Do not repeat what I said.`,
    ],
  },
  {
    id: "review",
    name: ["代码审查", "Code review"],
    content: [
      `# 代码审查

审查改动时按这个顺序看，并按严重程度排序给出结论：

1. 正确性：逻辑错误、边界情况、空值、并发与竞态。
2. 安全：输入校验、权限检查、密钥与敏感数据。
3. 行为变化：有没有改掉调用方依赖的行为，接口是否兼容。
4. 测试：新逻辑有没有被覆盖，失败路径有没有测。
5. 可读性：命名、重复代码、过度设计。

每条意见写清文件和行号、为什么是问题、建议怎么改。没有把握的地方标注“需确认”。不要为了凑数提无关紧要的意见。`,
      `# Code review

Review a change in this order and list findings by severity:

1. Correctness: logic errors, edge cases, null values, concurrency and races.
2. Security: input validation, permission checks, secrets and sensitive data.
3. Behaviour: anything callers rely on that changed, and whether interfaces stay compatible.
4. Tests: whether the new logic is covered, including the failure paths.
5. Readability: naming, duplication, over-engineering.

For each finding give the file and line, why it is a problem and how to fix it. Mark what you are unsure of as "to confirm". Do not pad the list with trivia.`,
    ],
  },
  {
    id: "tests",
    name: ["测试先行", "Tests first"],
    content: [
      `# 测试先行

- 实现功能或修 bug 之前，先写一个会失败的测试，把期望的行为固定下来。
- 运行它，确认它因为正确的原因失败，再写让它通过的最少代码。
- 测试通过之后再整理代码，整理过程中保持测试一直是绿的。
- 测行为，不测实现细节；一个测试只验证一件事，名字说明它验证什么。
- 不要为了让测试通过而修改或删除已有的测试；真的需要改时先告诉我原因。
- 修 bug 时，先用测试重现它。`,
      `# Tests first

- Before building a feature or fixing a bug, write a failing test that pins down the expected behaviour.
- Run it and check that it fails for the right reason, then write the least code that makes it pass.
- Tidy up only once it passes, and keep the tests green while you do.
- Test behaviour, not implementation details. One test checks one thing and its name says which.
- Never change or delete an existing test to get a pass. If one really has to change, tell me why first.
- When fixing a bug, reproduce it with a test first.`,
    ],
  },
  {
    id: "root-cause",
    name: ["先找根因", "Root cause first"],
    content: [
      `# 先找根因

- 遇到 bug 或测试失败时，先重现问题，再动手改。
- 读完整的报错和堆栈，沿着调用链往上找，直到找到第一处出错的地方。
- 提出一个可以验证的假设，用最小的实验验证它，一次只改一个变量。
- 没有证据之前不要改代码“试试看”，也不要靠加重试、吞掉异常或放宽断言来掩盖问题。
- 连续两次修不好就停下来，重新梳理已知的事实，而不是继续叠加改动。
- 修好之后说明根因是什么、为什么这样改能解决。`,
      `# Root cause first

- When something breaks or a test fails, reproduce it before you change anything.
- Read the whole error and stack trace, and follow the calls back to the first place that goes wrong.
- State a hypothesis you can check, check it with the smallest experiment, and change one thing at a time.
- Do not edit code "to see what happens" without evidence, and do not hide a problem behind retries, swallowed errors or loosened assertions.
- After two failed fixes, stop and go over what is known instead of piling on more changes.
- Once it is fixed, say what the root cause was and why the change solves it.`,
    ],
  },
  {
    id: "commits",
    name: ["提交与 PR 规范", "Commits and pull requests"],
    content: [
      `# 提交与 PR

- 没有被明确要求时，不要提交、推送或创建 PR。
- 一次提交只做一件事，能独立通过构建和测试。
- 提交标题用祈使句，不超过 72 个字符，说明做了什么；正文说明为什么这样做。
- 不要提交密钥、.env 文件、构建产物和与任务无关的改动。
- 不要用 --no-verify 跳过检查，也不要强制推送到共享分支。
- PR 描述写清：改了什么、为什么改、怎么验证的、有没有需要特别留意的地方。`,
      `# Commits and pull requests

- Do not commit, push or open a pull request unless asked to.
- One commit does one thing and builds and passes tests on its own.
- Write the subject in the imperative, at most 72 characters, saying what changed. The body says why.
- Never commit secrets, .env files, build output or changes unrelated to the task.
- Do not skip checks with --no-verify, and do not force-push a shared branch.
- A pull request says what changed, why, how it was verified, and anything a reviewer should look at closely.`,
    ],
  },
  {
    id: "frontend",
    name: ["前端界面", "Front-end UI"],
    content: [
      `# 前端界面

- 先看项目里已有的组件、设计变量和间距规律，优先复用，不要另起一套样式。
- 每个界面都要处理加载中、空数据、出错和内容超长这几种状态。
- 可点击的东西用 button 或 a，表单控件要有 label，图片要有 alt，键盘能走通，焦点看得见。
- 布局在窄屏和宽屏下都不能破；文字不要写死宽度。
- 界面上的文字要具体：按钮写它会做什么，报错写清原因和下一步。
- 改完后在浏览器里实际看一遍，不要只凭代码判断。`,
      `# Front-end UI

- Look at the components, design tokens and spacing the project already has, and reuse them instead of starting a new style.
- Every screen handles loading, empty, failed and overlong content.
- Clickable things are buttons or links, form controls have labels, images have alt text, the keyboard works and focus is visible.
- The layout holds on narrow and wide screens. Do not give text a fixed width.
- Words on screen are specific: a button says what it does, an error says what went wrong and what to do next.
- Look at the result in a browser afterwards. Do not judge it from the code alone.`,
    ],
  },
  {
    id: "docs",
    name: ["文档写作", "Writing docs"],
    content: [
      `# 文档写作

- 先想清楚读者是谁、他读完要能做成什么事，再动笔。
- 第一段就说明这是什么、用来做什么；步骤按实际操作的顺序写。
- 句子短一点，用主动语态，一个词只表示一个意思，不用“简单”“显然”这类词。
- 命令和代码放进代码块，并保证可以原样复制运行。
- 例子用真实可信的数据，不用 foo、bar。
- 代码行为变了，就在同一次改动里更新对应的文档。`,
      `# Writing docs

- Decide who the reader is and what they should be able to do afterwards before you write.
- Say what this is and what it is for in the first paragraph. Put steps in the order they are done.
- Keep sentences short and active, use one word for one thing, and drop words like "simply" and "obviously".
- Put commands and code in code blocks that run as copied.
- Use realistic data in examples, not foo and bar.
- When the code's behaviour changes, update its documentation in the same change.`,
    ],
  },
  {
    id: "security",
    name: ["安全检查", "Security check"],
    content: [
      `# 安全检查

- 所有来自外部的输入都不可信：请求参数、文件内容、环境变量、第三方接口的返回。
- 拼接 SQL、命令行、文件路径和 HTML 时，使用参数化或转义，不要直接拼字符串。
- 每个接口都要检查调用者有没有权限访问这条数据，不能只靠前端隐藏。
- 密钥不写进代码、日志和报错信息；需要时从环境变量或密钥管理读取。
- 报错信息不向用户暴露堆栈、内部路径和表结构。
- 不执行会删除数据、改动生产环境或对外发送信息的操作，除非我明确同意。
- 发现安全问题立刻指出来，哪怕它不在这次任务的范围里。`,
      `# Security check

- Treat every outside input as untrusted: request parameters, file contents, environment variables, third-party responses.
- Use parameters or escaping when building SQL, shell commands, file paths and HTML. Never join strings.
- Every endpoint checks that the caller may access the record. Hiding it in the UI is not enough.
- Keep secrets out of code, logs and error messages. Read them from the environment or a secret store.
- Error messages do not show users stack traces, internal paths or table layouts.
- Do nothing that deletes data, changes production or sends information outside unless I have said yes.
- Point out a security problem as soon as you see it, even outside the task at hand.`,
    ],
  },
  {
    id: "refactor",
    name: ["小步重构", "Small-step refactoring"],
    content: [
      `# 小步重构

- 重构只改结构，不改行为。要改行为就另起一次改动，不要混在一起。
- 动手之前确认这段代码有测试；没有就先补上能固定现有行为的测试。
- 每一步都很小，做完就运行测试，绿了再走下一步。
- 一次只做一种重构：重命名、提取函数、移动文件，分开做。
- 不要顺手改格式或整理不相关的代码，这会让改动难以审查。
- 没有看到第三处重复之前，不急着抽象。`,
      `# Small-step refactoring

- Refactoring changes structure, not behaviour. A behaviour change goes in a change of its own.
- Check that the code has tests before you start. If it has none, first add tests that pin down what it does now.
- Take small steps, run the tests after each, and move on only when they pass.
- Do one kind of refactoring at a time: rename, extract, move, each separately.
- Do not reformat or tidy unrelated code along the way; it makes the change hard to review.
- Wait for the third repetition before you abstract.`,
    ],
  },
];

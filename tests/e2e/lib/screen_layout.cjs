// #1398: assertions run against the real rendered screen, with a long plan fixture in Goal 1.
const FIXTURES = {
  en: {title: 'Prepare the release validation checklist for the enrollment and recovery workflows', check: 'Inspect every retained verification result'},
  ko: {title: '등록 및 복구 워크플로의 릴리즈 검증 체크리스트를 작성하고 결과를 정리합니다', check: '보존된 모든 검증 결과를 한 줄씩 확인합니다'},
};
const ownedPath = 'documentation/release-validation/registration-and-recovery/enterprise-platform-verification-notes.txt';
const task = '#start-tasks .startup-task:first-child';

async function checkScreen(page) {
  await page.run(`const root = document.documentElement;
    if (root.scrollWidth > root.clientWidth + 1) throw Error('screen has horizontal overflow');
    const controls = document.querySelectorAll('.startup-actions button.primary, .startup-review-footer button.primary, #review-footer button.primary');
    for (const control of controls) {
      if (visible(control) && control.scrollWidth > control.clientWidth + 1) {
        throw Error('action label is clipped: ' + text(control));
      }
    }
  `);
}

async function openTask(page) {
  if (!await page.run(`return document.querySelector(arg).open;`, task)) {
    await page.clickSelector(task + ' > summary', 'Open plan layout fixture');
  }
}

async function saveFields(page, values) {
  await openTask(page);
  for (const [key, value] of Object.entries(values)) {
    const id = await page.run(`return document.querySelector(arg.task + ' [data-key="' + arg.key + '"]').id;`, {task, key});
    await page.fill(id, value);
  }
}

async function verifyPlanLayout(page, resize) {
  await openTask(page);
  const original = await page.run(`const row = document.querySelector(arg);
    const values = Object.fromEntries(['prompt', 'paths', 'test_command'].map(key => [key, row.querySelector('[data-key="' + key + '"]').value]));
    return {values, language: document.documentElement.lang};
  `, task);
  for (const [language, sample] of Object.entries(FIXTURES)) {
    const command = ['node', '-e', Array.from({length: 16}, (_, i) => 'console.log(' + JSON.stringify(sample.check + ' ' + i) + ');').join('\n')];
    const prompt = [sample.title, ...Array.from({length: 29}, (_, i) => '- ' + sample.check + ' ' + (i + 1))].join('\n');
    await resize(1440, 960);
    await page.run(`AC_I18N.set(arg);`, language);
    await saveFields(page, {prompt, paths: ownedPath, test_command: JSON.stringify(command)});
    await page.click('start-edit', 'Save the long layout fixture');
    const title = sample.title.slice(0, 24);
    const rowTitle = `document.querySelector(${JSON.stringify(task + ' .task-oneline')})?.textContent`;
    await page.until(`q('start-edit').disabled && ${rowTitle}?.includes(${JSON.stringify(title)})`, 'long plan rendered after save');

    for (const width of [840, 1440]) {
      await resize(width, 960);
      await checkScreen(page);
      await page.run(`const row = document.querySelector(arg.task), summary = row.querySelector('summary');
        const targets = document.querySelectorAll('#start-goal-info .goal-info-content, #start-plan-summary > *, #start-tasks summary .task-oneline, #start-tasks summary .task-check');
        const rendered = [...targets].filter(visible).map(node => node.textContent.trim()).join(' ');
        const count = marker => rendered.split(marker).length - 1;
        // Clipped one-line values retain their full content and tooltip. Textarea values and
        // optional Markdown previews are intentional repeats and are outside these surfaces.
        if (count(arg.title) !== 1) throw Error('plan title copies: ' + count(arg.title) + ' in ' + rendered.slice(0, 420));
        const check = summary.querySelector('.task-check');
        if (!check.title.includes(arg.check) || count(arg.check + ' 0') !== 1) {
          throw Error('verification command copies: ' + count(arg.check + ' 0'));
        }
        for (const node of summary.querySelectorAll('.task-oneline, .task-owner, .task-check')) {
          if (getComputedStyle(node).whiteSpace !== 'nowrap') throw Error('a task summary wraps: ' + node.className);
          if (node.scrollWidth > node.clientWidth + 1 && getComputedStyle(node).textOverflow !== 'ellipsis') {
            throw Error('a task summary clips without an ellipsis: ' + node.className);
          }
        }
      `, {task, title, check: sample.check});

      await openTask(page);
      await page.run(`const row = document.querySelector(arg.task);
        const prompt = row.querySelector('[data-key="prompt"]'), bounds = row.getBoundingClientRect();
        const area = prompt.getBoundingClientRect();
        if (prompt.value !== arg.prompt || area.left < bounds.left || area.right > bounds.right ||
            prompt.rows > 12 || prompt.scrollHeight <= prompt.clientHeight) throw Error('the editor does not contain the full scrollable prompt');
        if (row.querySelector('[data-key="paths"]').value !== arg.ownedPath) throw Error('the editor changed the owned path');
        if (row.querySelector('[data-key="test_command"]').value !== arg.command) throw Error('the editor changed the verification arguments');
      `, {task, prompt, command: JSON.stringify(command), ownedPath});
      await page.clickSelector(task + ' > summary', 'Close plan layout fixture editor');
    }
  }
  await resize(1440, 960);
  await page.run(`AC_I18N.set(arg);`, original.language);
  await saveFields(page, original.values);
  await page.click('start-edit', 'Restore the original Goal 1 plan');
  const rowTitle = `document.querySelector(${JSON.stringify(task + ' .task-oneline')})?.textContent`;
  await page.until(`q('start-edit').disabled && ${rowTitle} === ${JSON.stringify(original.values.prompt)}`, 'original plan restored');
}

module.exports = {checkScreen, verifyPlanLayout};

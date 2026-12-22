// #1405: the coordinator must recover evidence reads without replacing a changed candidate silently.
const assert = require('node:assert/strict');
const {mkdtempSync, rmSync} = require('node:fs');
const {tmpdir} = require('node:os');
const path = require('node:path');
const {execFileSync} = require('node:child_process');
const {pathToFileURL} = require('node:url');
const {findChrome, launch} = require('./design_parity/cdp.cjs');

const common = `
  SIM.home.run_available = true;
  SIM.home.run_state = 'approved';
  SIM.room.report.state = 'approved';
  SIM.room.report.tasks.forEach(task => task.status = 'completed');
  SIM.room.report.candidate = {commit:'a'.repeat(40)};
  SIM.room.report.diff_hash = 'diff-a';
  window.attempts = 0;
  SIM.reply.evidence = () => {
    attempts++;
    const result = {revision:SIM.room.revision, report:structuredClone(SIM.room.report),
      test_output:[], diff:'+'+SIM.room.report.diff_hash, truncated:false};
    INJECT
    return result;
  };
`;
const cases = {
  stale: `if(attempts === 1) SIM.room.revision = 'x2';`,
  failure: `if(attempts === 1) throw Error('temporary evidence failure');`,
  changed: '',
  task: '',
};
const chrome = findChrome();
if (!chrome) process.exit(77);
const dir = mkdtempSync(path.join(tmpdir(), 'ac-review-retry-'));
const file = path.join(dir, 'app.html');
execFileSync(process.execPath, ['tests/ui_sim/build.cjs', process.cwd(), file]);

(async () => {
  let browser;
  try {
    browser = await launch(chrome, {width:1280,height:900});
    for (const [kind, injection] of Object.entries(cases)) {
      if (process.argv[2] && process.argv[2] !== kind) continue;
      const url = pathToFileURL(file).href;
      await browser.goto(url);
      const preset = common.replace('INJECT', injection) + (kind === 'task'
        ? "SIM.home.run_state='running';SIM.room.report.state='running';SIM.room.report.tasks[0].status='running';" : '');
      await browser.eval(`sessionStorage.setItem('SIM_PRESET',${JSON.stringify(preset)})`);
      await browser.goto(url);
      const result = await browser.eval(`(async () => {
        const q = id => document.getElementById(id), primary = q('review-primary');
        const until = async (condition, label, ms = 8500) => {
          const end = Date.now()+ms;
          while (!condition() && Date.now()<end) await wait(50);
          if (!condition()) throw Error(label + ' (evidence requests: ' + attempts + ')');
        };
        if (${JSON.stringify(kind)} === 'task') {
          await until(() => !q('start-tab-tasks').disabled, 'task step available');
          q('start-tab-tasks').click();
          await until(() => SIM.log.some(item => item.kind === 'task'), 'running task requested');
          await wait(100);
          if (q('notice').textContent.includes('is not defined')) throw Error(q('notice').textContent);
          return {task:true};
        }
        await until(() => !q('start-tab-merge').disabled, 'review step available');
        q('start-tab-merge').click();
        const changed = ${JSON.stringify(kind)} === 'changed';
        await until(() => attempts === (changed ? 1 : 2) && primary.dataset.mode === 'merge' && !primary.disabled,
          'automatic evidence restores merge');
        if (changed) {
          SIM.room.revision = 'x2';
          SIM.room.report.candidate = {commit:'b'.repeat(40)};
          SIM.room.report.diff_hash = 'diff-b';
          document.dispatchEvent(new Event('visibilitychange'));
          await until(() => primary.dataset.mode === 'open' && !primary.disabled, 'changed candidate requires explicit review');
          if (attempts !== 1 || !q('diff').textContent.includes('diff-a') || q('review-stale').hidden) {
            throw Error('background refresh replaced visible evidence');
          }
          SIM.hang.evidence = true;
          primary.click();
          await until(() => attempts === 1 && SIM.waiters.evidence?.length === 1, 'manual evidence starts');
          q('review-latest').click();
          await wait(150);
          if (SIM.waiters.evidence.length !== 1) throw Error('overlapping evidence requests');
          SIM.hang.evidence = false;
          SIM.release('evidence');
          await until(() => primary.dataset.mode === 'merge' && !primary.disabled && q('diff').textContent.includes('diff-b'),
            'explicit review enables the new candidate');
        }
        return {attempts, mode:primary.dataset.mode};
      })()`);
      if (kind === 'task') {
        assert.deepEqual(result, {task:true}, kind);
        console.log('running task renders without a review evidence error');
        continue;
      }
      assert.deepEqual(result, {attempts:2,mode:'merge'}, kind);
      console.log(kind + ': review evidence recovered with two requests');
    }
  } finally {
    if (browser) await browser.close();
    rmSync(dir, {recursive:true,force:true});
  }
})().catch(error => { console.error(error); process.exitCode=1; });

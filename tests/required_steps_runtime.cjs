const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {execFileSync} = require('node:child_process');
const {pathToFileURL} = require('node:url');
const {findChrome, launch} = require('./design_parity/cdp.cjs');

(async()=>{
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),'ac-required-steps-'));
  try {
    const app=path.join(dir,'app.html');
    execFileSync(process.execPath,['tests/ui_sim/build.cjs',process.cwd(),app]);
    const browser=await launch(findChrome(),{width:1050,height:900});
    try {
      await browser.goto(pathToFileURL(app).href);
      const observed=await browser.eval(`(async()=>{
        const q=id=>document.getElementById('start-'+id);
        for(let i=0;i<100&&!q('goal').value;i++)await wait(25);
        const set=(id,value)=>{const input=q(id);input.value=value;input.dispatchEvent(new Event('input',{bubbles:true}));};
        set('name','');
        let initial=SIM.log.filter(r=>r.kind==='save').length;
        q('save').click();
        await wait(160);
        const nextBlocked=q('tab-workspace').getAttribute('aria-selected')==='true'&&document.activeElement===q('name');
        const nextDidNotSave=initial===SIM.log.filter(r=>r.kind==='save').length;
        const help=q('name').getAttribute('aria-describedby');
        const hint=help&&help.split(' ').some(id=>{const node=document.getElementById(id);return node&&!node.hidden&&node.textContent.trim();});
        q('name').dispatchEvent(new CompositionEvent('compositionstart',{bubbles:true}));
        q('tab-review').click();
        const stayedDuringComposition=q('tab-workspace').getAttribute('aria-selected')==='true';
        q('name').dispatchEvent(new CompositionEvent('compositionend',{bubbles:true}));
        q('save-only').click();
        await wait(140);
        const plainSaved=SIM.log.some(r=>r.kind==='save');
        set('name','Fixture');
        set('repository','');
        q('tab-workspace').dispatchEvent(new KeyboardEvent('keydown',{key:'End',bubbles:true}));
        const keyboardBlocked=q('tab-workspace').getAttribute('aria-selected')==='true'&&document.activeElement===q('repository');
        set('repository','/tmp/sim-repo');
        q('tab-team').click();
        const teamWithEmptyRoles=q('tab-team').getAttribute('aria-selected')==='true';
        q('tab-workspace').click();
        const backward=q('tab-workspace').getAttribute('aria-selected')==='true';
        return {nextBlocked,nextDidNotSave,hint:!!hint,stayedDuringComposition,plainSaved,keyboardBlocked,teamWithEmptyRoles,backward};
      })()`);
      for(const [key,value] of Object.entries(observed))assert.ok(value,key);
      for(const language of ['ko','en']){
        const setup="SIM.home.proposal=SIM.proposal('ready');";
        await browser.eval(`sessionStorage.setItem('SIM_PRESET',${JSON.stringify(setup)})`);
        await browser.goto(pathToFileURL(app).href);
        const plan=await browser.eval(`(async()=>{
          const q=id=>document.getElementById('start-'+id);
          for(let i=0;i<100&&!q('tasks').children.length;i++)await wait(25);
          AC_I18N.set('${language}');
          q('tab-review').click();
          const card=q('tasks').firstElementChild;
          const path=card.querySelector('[data-key=paths]');
          path.value=' ';
          path.dispatchEvent(new Event('input',{bubbles:true}));
          q('edit').click();
          const hint=document.getElementById(path.id+'-required');
          return {focused:document.activeElement===path,opened:card.open,message:hint?.textContent,
            required:path.getAttribute('aria-required'),sent:SIM.log.some(record=>record.kind==='edit')};
        })()`);
        assert.ok(plan.focused&&plan.opened,`${language}: expand and focus the incomplete task`);
        assert.equal(plan.required,'true');
        assert.equal(plan.sent,false);
        assert.match(plan.message,language==='ko'?/소유 경로/:/owned path/);
      }
      const staleRole="SIM.home.config.roles={testing:[{agent:'retired-agent'}]};";
      await browser.eval(`sessionStorage.setItem('SIM_PRESET',${JSON.stringify(staleRole)})`);
      await browser.goto(pathToFileURL(app).href);
      const missingRole=await browser.eval(`(async()=>{
        const q=id=>document.getElementById('start-'+id);
        for(let i=0;i<100&&!q('goal').value;i++)await wait(25);
        q('tab-workspace').dispatchEvent(new KeyboardEvent('keydown',{key:'End',bubbles:true}));
        return {team:q('tab-team').getAttribute('aria-selected')==='true',
          focus:document.activeElement===q('roles-missing'),
          message:q('roles-missing').textContent};
      })()`);
      assert.ok(missingRole.team&&missingRole.focus,'skipping ahead stops at a retired role assignment');
      assert.match(missingRole.message,/retired-agent/);
      const archived="SIM.home.run_state='completed';SIM.home.config.goal='';SIM.home.proposal=SIM.proposal('ready');";
      await browser.eval(`sessionStorage.setItem('SIM_PRESET',${JSON.stringify(archived)})`);
      await browser.goto(pathToFileURL(app).href);
      assert.equal(await browser.eval(`(async()=>{
        const q=id=>document.getElementById('start-'+id);
        for(let i=0;i<100&&!q('tasks').children.length;i++)await wait(25);
        q('tab-workspace').click();
        q('tab-review').click();
        return q('tab-review').getAttribute('aria-selected');
      })()`),'true','completed Goal can open Plan review with old metadata');
    } finally { await browser.close(); }
  } finally { fs.rmSync(dir,{recursive:true,force:true}); }
})().catch(error=>{console.error(error);process.exitCode=1;});

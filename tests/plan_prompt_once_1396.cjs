// #1396: the plan review shows a task prompt once: its first line while the row is collapsed, the full text in the editor while it is open.
const fs=require('fs'),path=require('path'),os=require('os'),{execFileSync}=require('child_process'),{pathToFileURL}=require('url');
const {findChrome,launch}=require('./design_parity/cdp.cjs');
(async()=>{const chrome=findChrome();if(!chrome)throw Error('Chrome required');const dir=fs.mkdtempSync(path.join(os.tmpdir(),'ac-plan-prompt-1396-'));let b;
try{const file=path.join(dir,'app.html'),url=pathToFileURL(file).href;execFileSync(process.execPath,['tests/ui_sim/build.cjs',process.cwd(),file]);b=await launch(chrome,{width:1280,height:960});
const prompt=['UNIQUE-FIRST-LINE',...Array(29).fill('- step')].join('\n');
const changed="SIM.home.proposal.replan={completed_phases:['p1'],changes:[{id:SIM.home.proposal.plan.tasks[0].id,kind:'changed',fields:['prompt']}]};";
for(const extra of ['',changed])for(const lang of ['ko','en']){
 const preset=`SIM.home.proposal=SIM.proposal('ready');SIM.home.proposal.plan.tasks[0].prompt=${JSON.stringify(prompt)};${extra}`;
 await b.goto(url);await b.eval(`sessionStorage.setItem('SIM_PRESET',${JSON.stringify(preset)})`);await b.goto(url);
 await b.eval(`(async()=>{const end=Date.now()+6000;while(!document.querySelector('#start-tasks .task-check')){if(Date.now()>end)throw Error('Plan did not render');await new Promise(r=>setTimeout(r,30));}document.getElementById('start-tab-review').click();AC_I18N.set('${lang}');})()`);
 const result=await b.eval(`(async()=>{const tick=()=>new Promise(r=>setTimeout(r,60)),row=document.querySelector('#start-tasks .startup-task'),line=row.querySelector('.task-oneline'),id=row.querySelector('[data-key=id]').value,edit=row.querySelector('[data-key=prompt]');
  const roots=[document.getElementById('start-goal-info'),document.getElementById('start-panel-review')],seen=()=>roots.reduce((n,r)=>n+r.innerText.split('UNIQUE-FIRST-LINE').length-1,0);
  const expect=(ok,what)=>{if(!ok)throw Error(what+': '+roots.map(r=>r.innerText).join(' | ').slice(0,900));};
  expect(seen()===1&&line.textContent.includes('UNIQUE-FIRST-LINE'),'collapsed row shows the first line once');
  expect(['.plan-position','.plan-detail'].every(s=>document.querySelector('#start-plan-summary '+s).textContent.includes(id)),'strip names the task by id');
  row.querySelector('summary').click();await tick();
  expect(row.open&&seen()===0&&edit.value.includes('UNIQUE-FIRST-LINE'),'open row keeps the prompt only in the editor');
  expect(line.textContent.includes(id),'open row is named by id');
  expect(!${JSON.stringify(extra)}||line.querySelector('.plan-change'),'change tag survives');
  expect(edit.rows<=12&&edit.scrollHeight>edit.clientHeight,'long prompt scrolls inside the editor, rows '+edit.rows);
  row.querySelector('summary').click();await tick();expect(seen()===1,'collapsing brings the first line back');return 'prompt shown once';})()`);console.log(lang,extra?'replan':'plan',result);
}
}finally{if(b)await b.close();fs.rmSync(dir,{recursive:true,force:true});}})().catch(e=>{console.error(e);process.exitCode=1;});

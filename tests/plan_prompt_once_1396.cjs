// #1396: the row keeps its first-line title, the editor keeps full text, and the summary shows only conflicts.
const fs=require('fs'),path=require('path'),os=require('os'),{execFileSync}=require('child_process'),{pathToFileURL}=require('url');
const {findChrome,launch}=require('./design_parity/cdp.cjs');
(async()=>{const chrome=findChrome();if(!chrome)throw Error('Chrome required');const dir=fs.mkdtempSync(path.join(os.tmpdir(),'ac-plan-prompt-1396-'));let b;
try{const file=path.join(dir,'app.html'),url=pathToFileURL(file).href;execFileSync(process.execPath,['tests/ui_sim/build.cjs',process.cwd(),file]);b=await launch(chrome,{width:1280,height:960});
const prompt=['UNIQUE-FIRST-LINE',...Array(29).fill('- step')].join('\n');
const command=['node','-e',Array(16).fill('console.log("CHECK-CONTENT");').join('\n')];
const changed="SIM.home.proposal.replan={completed_phases:['p1'],changes:[{id:SIM.home.proposal.plan.tasks[0].id,kind:'changed',fields:['prompt']},{id:'removed-task',kind:'removed',task:{id:'removed-task',prompt:'UNIQUE-REMOVED-LINE\\nRemoved details'}}]};";
for(const width of [840,1280])for(const extra of ['',changed])for(const [lang,theme] of [['ko','light'],['en','dark']]){
 const preset=`SIM.home.proposal=SIM.proposal('ready');SIM.home.proposal.plan.tasks.length=${extra?2:1};${extra?"SIM.home.proposal.plan.tasks[1].paths=['src/a'];":''}SIM.home.proposal.plan.tasks[0].prompt=${JSON.stringify(prompt)};SIM.home.proposal.plan.tasks[0].test_command=${JSON.stringify(command)};SIM.reply.edit=p=>{SIM.home.proposal.plan.tasks=p.tasks;SIM.home.proposal.digest='1396-edited';SIM.home.revision='r2';return {};};${extra}`;
 await b.viewport(width,900);
 await b.goto(url);await b.eval(`sessionStorage.setItem('SIM_PRESET',${JSON.stringify(preset)})`);await b.goto(url);
 await b.eval(`(async()=>{const end=Date.now()+6000;while(!document.querySelector('#start-tasks .task-check')){if(Date.now()>end)throw Error('Plan did not render');await new Promise(r=>setTimeout(r,30));}document.getElementById('start-tab-review').click();AC_I18N.set('${lang}');document.documentElement.dataset.theme='${theme}';})()`);
 const result=await b.eval(`(async()=>{const tick=()=>new Promise(r=>setTimeout(r,60)),row=document.querySelector('#start-tasks .startup-task'),line=row.querySelector('.task-oneline'),id=row.querySelector('[data-key=id]').value,edit=row.querySelector('[data-key=prompt]');
  const roots=[document.getElementById('start-goal-info'),document.getElementById('start-panel-review')],seen=()=>roots.reduce((n,r)=>n+r.innerText.split('UNIQUE-FIRST-LINE').length-1,0);
  const expect=(ok,what)=>{if(!ok)throw Error(what+': '+roots.map(r=>r.innerText).join(' | ').slice(0,900));};
  expect(seen()===1&&line.textContent.includes('UNIQUE-FIRST-LINE'),'collapsed row shows the first line once');
  const summary=document.querySelector('#start-plan-summary'),status=summary.querySelector('.plan-position');
  expect(!summary.querySelector('.plan-detail'),'duplicate grey detail strip is absent');
  expect(!/Phase|Task|UNIQUE-FIRST-LINE|CHECK-CONTENT|node -e/.test(summary.textContent),'summary contains only path status');
  const clashes=${JSON.stringify(Boolean(extra))};
  const expected=${JSON.stringify(lang==='ko'?'소유 경로가 겹칩니다: task-1 / task-2':'Owned paths overlap: task-1 / task-2')};
  expect(clashes?(!summary.hidden&&status?.textContent===expected):(summary.hidden&&summary.getBoundingClientRect().height===0&&!status),'shows a path warning only on overlap');
  const foldedCheck=row.querySelector('.task-check');
  expect(foldedCheck.title.includes('CHECK-CONTENT'),'folded row retains the verification command');
  row.querySelector('summary').click();await tick();
  expect(row.open&&seen()===1&&edit.value===${JSON.stringify(prompt)},'open row keeps the first-line title and the full editor text');
  expect(row.querySelector('[data-key=test_command]').value===${JSON.stringify(JSON.stringify(command))},'editor retains the complete command arguments');
  const title=line.querySelector('.plan-title')||line;
  expect(title.textContent==='UNIQUE-FIRST-LINE'&&getComputedStyle(title).textOverflow==='ellipsis','row title stays on one line on open');
  expect(roots[0].textContent.includes(id)&&!roots[0].textContent.includes('UNIQUE-FIRST-LINE'),'goal line names the task by id');
  expect(!row.querySelector('h3')?.textContent.includes(id),'editor has no second task heading');
  expect(!${JSON.stringify(extra)}||line.querySelector('.plan-change'),'change tag survives');
  expect(edit.rows<=12&&edit.scrollHeight>edit.clientHeight,'long prompt scrolls inside the editor, rows '+edit.rows);
  const area=edit.getBoundingClientRect(),bounds=row.getBoundingClientRect();
  expect(area.width>0&&area.left>=bounds.left&&area.right<=bounds.right,'editor fits open row');
  edit.value='EDITED-FIRST-LINE\\nStill editing';edit.dispatchEvent(new Event('input',{bubbles:true}));
  row.querySelector('summary').click();await tick();
  expect(!row.open&&seen()===0&&line.textContent.includes('EDITED-FIRST-LINE'),'collapse shows the unsaved first line');
  row.querySelector('summary').click();await tick();expect(edit.value.startsWith('EDITED-FIRST-LINE')&&line.textContent.includes('EDITED-FIRST-LINE'),'reopening keeps the draft title and editor');
  if(${JSON.stringify(extra)}){
    const removed=document.querySelector('#start-plan-removed details');
    expect(removed.querySelector('summary').textContent.includes('UNIQUE-REMOVED-LINE'),'removed task first line is shown while collapsed');
    removed.querySelector('summary').click();await tick();
    expect(removed.querySelector('summary').textContent.includes('UNIQUE-REMOVED-LINE')&&removed.querySelector('.task-prompt').textContent.includes('UNIQUE-REMOVED-LINE'),'removed task retains its title when opened');
    const paths=document.querySelector('#start-tasks .startup-task:nth-child(2) [data-key=paths]');
    paths.value='docs';paths.dispatchEvent(new Event('input',{bubbles:true}));
    document.getElementById('start-edit').click();
    for(let i=0;i<60&&!summary.hidden;i++)await tick();
    expect(SIM.log.some(entry=>entry.kind==='edit')&&summary.hidden&&!summary.children.length,'saving non-overlapping paths removes the warning');
  }
  return 'prompt, verification and path status passed';})()`);console.log(width,theme,lang,extra?'replan':'plan',result);
}
}finally{if(b)await b.close();fs.rmSync(dir,{recursive:true,force:true});}})().catch(e=>{console.error(e);process.exitCode=1;});

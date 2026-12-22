// #1381: the opaque edge of the sticky review footer must leave both progress messages readable.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {execFileSync} = require('node:child_process');
const {pathToFileURL} = require('node:url');
const {findChrome, launch} = require('./design_parity/cdp.cjs');

(async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ac-review-progress-'));
  let browser;
  try {
    const file = path.join(dir, 'app.html');
    execFileSync(process.execPath, ['tests/ui_sim/build.cjs', process.cwd(), file]);
    const url = pathToFileURL(file).href;
    browser = await launch(findChrome(), {width:1280,height:900});
    await browser.goto(url);
    const gaps = [];
    for (const [width,height] of [[1280,900],[840,480]]) {
      await browser.viewport(width,height);
      for (const theme of ['light','dark']) {
        for (const kind of ['start','plan','replan']) {
          const preset = "SIM.home.proposal=SIM.proposal('ready');SIM.home.run_available=false;" +
            (kind === 'replan' ? `SIM.home.proposal.slug='g';SIM.home.proposal.slug_phase='p2';
              SIM.home.slugs=[{slug:'g',active:true,goal:SIM.home.config.goal,plan:{phases:[]},
                progress:{current_phase:'p2',phases:[1,2].map(n=>({id:'p'+n,name:'Phase '+n,
                  stage:n===1?'completed':'task',task:[],completed:[],verification:[]}))}}];` : '');
          await browser.eval(`sessionStorage.setItem('SIM_PRESET',${JSON.stringify(preset)})`);
          await browser.goto(url);
          const gap = await browser.eval(`(async()=>{
            const q=id=>document.getElementById('start-'+id);
            const wait=async(f,what)=>{
              const until=Date.now()+7000;
              while(!f()){
                if(Date.now()>until)throw Error(what);
                await new Promise(resolve=>setTimeout(resolve,30));
              }
            };
            await wait(()=>q('tasks').firstElementChild,'plan did not load');
            document.documentElement.dataset.theme='${theme}';
            q('tab-review').click();
            if('${kind}'!=='start')SIM.home.proposal={...SIM.home.proposal,phase:'planning',digest:null,plan:null};
            SIM.home.job={id:'footer-test',kind:'${kind==='start'?'start':'plan'}',state:'running',started_ms:Date.now()};
            const progress=q('${kind==='start'?'run':'plan'}-progress');
            const panel=q('panel-review');
            await wait(()=>!panel.hidden&&!progress.hidden&&progress.textContent.trim(),'progress not shown');
            if('${kind}'==='replan')await wait(()=>panel.classList.contains('plan-pending'),'later phase not pending');
            panel.scrollTop=panel.scrollHeight;
            const footer=panel.querySelector('.startup-review-footer');
            return footer.getBoundingClientRect().top-progress.getBoundingClientRect().bottom;
          })()`);
          gaps.push({width,theme,kind,gap});
        }
      }
    }
    const clipped = gaps.filter(({gap}) => gap < 19.5);
    assert.deepEqual(clipped,[], 'the footer paints a 20px band above its top');
    console.log('Review progress stays above the sticky footer:', JSON.stringify(gaps));
  } finally {
    if (browser) await browser.close();
    fs.rmSync(dir,{recursive:true,force:true});
  }
})().catch(error=>{console.error(error);process.exitCode=1;});

const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {execFileSync} = require('node:child_process');
const {pathToFileURL} = require('node:url');
const {findChrome, launch} = require('./design_parity/cdp.cjs');

(async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ac-tool-progress-'));
  let browser;
  try {
    const file = path.join(dir, 'app.html');
    execFileSync(process.execPath, ['tests/ui_sim/build.cjs', process.cwd(), file]);
    browser = await launch(findChrome(), {width:1100,height:700});
    await browser.goto(pathToFileURL(file).href);
    await browser.eval(`(async()=>{
      const q=id=>document.getElementById(id);
      const wait=async(f,why)=>{
        const end=Date.now()+8000;
        while(!f()){
          if(Date.now()>end)throw Error(why);
          await new Promise(resolve=>setTimeout(resolve,30));
        }
      };
      await new Promise(resolve=>setTimeout(resolve,1500));
      const events=[];
      const push=(payload)=>events.push({seq:events.length+1,at:Date.now()+events.length,payload});
      const beat=(id,seconds)=>push({type:'tool_progress',tool_use_id:id,tool_name:'PreToolUse',elapsed_time_seconds:seconds,heartbeat:true});
      push({type:'control_request',request:{tool_name:'Bash',input:{command:'printf first\\nprintf second'}}});
      for(let i=0;i<25;i++)push({type:'assistant',message:{content:[{type:'text',text:'Agent report '+i}]}});
      beat('distinct-a',20);beat('distinct-b',30);beat('distinct-a',30);
      push({type:'tool_progress',heartbeat:true});
      SIM.home.run_available=true;SIM.home.run_state='running';
      SIM.reply.task=p=>({task:SIM.room.report.tasks[p.index],events:structuredClone(events),knowledge:[],stdout:events.map(e=>JSON.stringify(e.payload)).join('\\n'),stderr:''});
      await wait(()=>!q('start-tab-tasks').disabled,'room available');
      q('start-tab-tasks').click();
      const log=q('activity');
      const rows=()=>Array.from(log.querySelectorAll('.tool-progress'));
      await wait(()=>log.textContent.includes('PreToolUse'),'progress with a body appeared');
      if(rows().length!==2||!rows().every(row=>row.textContent.includes('30')))throw Error('one row per tool invocation');
      const [a,b]=rows();
      log.querySelector('details').open=true;log.scrollTop=60;
      const scroll=log.scrollTop;
      if(!scroll)throw Error('timeline is scrollable');
      beat('distinct-b',45);beat('distinct-a',60);
      await wait(()=>a.textContent.includes('60')&&b.textContent.includes('45'),'progress updated in place');
      if(rows()[0]!==a||rows()[1]!==b||!log.querySelector('details').open||log.scrollTop!==scroll)throw Error('update changed timeline state');
      const raw=q('stdout').textContent;
      for(const n of [20,30,45,60])if(!raw.includes('"elapsed_time_seconds": '+n))throw Error('raw log lost '+n);
      if(raw.split('"type": "tool_progress"').length!==7)throw Error('raw log did not keep each heartbeat');
      push({type:'user',message:{content:[{type:'tool_result',tool_use_id:'distinct-a',content:'done'}]}});
      await wait(()=>rows().length===1&&rows()[0]===b,'only the completed call settled');
      push({type:'result',result:'finished'});
      await wait(()=>rows().length===0,'turn completion settles remaining progress');
    })()`);
    console.log("Tool progress coalesces by call without disturbing the transcript or raw log.");
  } finally {
    if(browser) await browser.close();
    fs.rmSync(dir,{recursive:true,force:true});
  }
})().catch(error=>{console.error(error);process.exitCode=1;});

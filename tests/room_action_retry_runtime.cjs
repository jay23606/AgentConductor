const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('src/ui/room_actions.js', 'utf8');
const target = {id:'a', attempt:1, status:'permission_denied', error:'CLI refused'};
const report = state => ({
  state, tasks:[target], plan:{tasks:[{id:'a',agent:'claude'}],agents:[{id:'claude',permission_mode:'full_access'}]}
});
const old = {run_dir:'same',revision:'old',report:report('running')};
const fresh = {run_dir:'same',revision:'fresh',report:report('blocked')};
const action = {kind:'native_callback',agent:'claude'};
const refusal = {accepted:false,stale:true,message:'stale'};

async function click(next, second) {
  const requests = [], notices = [];
  const env = vm.createContext({
    snapshot:old, roomStopped:false, action, polling:null, renderSnapshot:()=>{},
    notice:(message, error) => { if (error) notices.push(message); },
    poll:async()=>{},
    request:async packet => {
      requests.push(packet);
      assert.equal(vm.runInContext("pendingRoomActions",env),1);
      if (packet.kind === 'snapshot') return next;
      return packet.revision === 'old' ? refusal : second;
    },
  });
  vm.runInContext(source, env);
  return {accepted:await vm.runInContext('act(action)',env), requests, notices};
}

(async()=>{
  const accepted = await click(fresh,{accepted:true,id:'job',kind:'native_callback'});
  assert.equal(accepted.accepted,true);
  assert.deepEqual(accepted.requests.map(r=>r.revision),['old',undefined,'fresh']);
  assert.deepEqual(accepted.notices,[]);
  const changed = structuredClone(fresh);
  changed.report.tasks[0].attempt++;
  const noRetry = await click(changed,refusal);
  assert.equal(noRetry.accepted,false);
  assert.equal(noRetry.requests.length,2);
  const refusedAgain = await click(fresh,refusal);
  assert.equal(refusedAgain.accepted,false);
  assert.equal(refusedAgain.requests.length,3);
  assert.deepEqual(refusedAgain.notices,['stale']);
})().catch(error=>{console.error(error);process.exitCode=1});

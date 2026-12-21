// Retry only an explicit rejection before mutation. A transport timeout may have executed the request.
const retryableActions = new Set(['native_callback','resume','effort','model','schedule','coordinator_request','revise']);
let retryableJob, pendingRoomActions=0;
function stillOffered(action, before, next) {
  if (roomStopped || next.run_dir !== before.run_dir || next.job?.state === 'running') return false;
  if (globalThis.acGoalReadOnly?.blocks(next,{kind:'action',action})) return false;
  const state = next.report.state, oldState = before.report.state;
  const target = next.report.tasks.find(t => t.id === action.task);
  const oldTask = before.report.tasks.find(t => t.id === action.task);
  if (action.kind === 'resume') return ['ready','stopped'].includes(state) && ['ready','stopped'].includes(oldState) || state === oldState && ['failed','blocked','waiting_availability','waiting_tool_approval'].includes(state);
  if (action.kind === 'native_callback') {
    if (state !== 'blocked' || !['running','blocked'].includes(oldState)) return false;
    const stillDenied = next.report.tasks.some(task => {
      const previous = before.report.tasks.find(entry => entry.id === task.id);
      return task.status === 'permission_denied' && previous?.status === task.status &&
        task.attempt === previous.attempt && task.error === previous.error &&
        next.report.plan.tasks.some(plan => plan.id === task.id && plan.agent === action.agent);
    });
    return stillDenied && next.report.plan.agents.some(a => a.id === action.agent && a.permission_mode === 'full_access');
  }
  if (action.kind === 'coordinator_request') return state === oldState && !!next.coordinator && next.coordinator === before.coordinator;
  return state === oldState && !!target && target.attempt === oldTask?.attempt && target.status === oldTask.status;
}
async function act(action,revision=snapshot?.revision,wait,onTimeout,onAccepted,retried=false) {
  if(roomStopped)return false;
  const before = snapshot;
  if(globalThis.acGoalReadOnly?.blocks(before,{kind:'action',action})){
    notice(globalThis.acGoalReadOnly.reason,true);return false;
  }
  const serial = !['quota','stop','tool_approve','tool_reject'].includes(action.kind);
  if(serial){pendingRoomActions++;if(snapshot)renderSnapshot();}
  try {
    let accepted=await request({kind:'action',revision,action},false,wait);
    if(accepted.stale) {
      if(!retried && retryableActions.has(action.kind)) {
        const fresh=await request({kind:'snapshot'});
        if(stillOffered(action,before,fresh)){
          retried=true;
          accepted=await request({kind:'action',revision:fresh.revision,action},false,wait);
        }
      }
      if(accepted.stale) throw Error(accepted.message);
    }
    if(accepted.id && !retried && retryableActions.has(action.kind)) retryableJob={id:accepted.id,action,before};
    onAccepted?.(accepted);
    if(action.kind!=='quota')notice(()=>(accepted.message||acMessage("room.accepted_waiting_for_the_coordinator", {value1:pretty(accepted.kind)})));
    await polling;
    await poll();return true;
  } catch(e) {
    if(e.transport)onTimeout?.();
    if(action.kind!=='quota'||e.message===acMessage('native.repository_action_finishing'))notice(e.message,true);
    await poll();return false;
  } finally {
    if(serial){pendingRoomActions--;if(!roomStopped && snapshot)renderSnapshot();}
  }
}
function retryRefusedJob(job) {
  if (retryableJob?.id !== job.id) return false;
  const retry=retryableJob;
  retryableJob=null;
  const current=snapshot;
  if(!job.stale || !stillOffered(retry.action,retry.before,current)) return false;
  setTimeout(()=>{
    if (snapshot?.run_dir === current.run_dir && stillOffered(retry.action,retry.before,snapshot))
      act(retry.action,snapshot.revision,undefined,undefined,undefined,true);
    else if (!roomStopped && snapshot?.run_dir === current.run_dir) notice(job.error,true);
  },0);
  return true;
}

// GitHub #689: the approval-waiting card is the mock's: the summary, then a footer with Reject, Request changes and Review changes
// (Approve once the evidence has been opened and the candidate can be approved). The tabs and the direction field wait behind them.
let reviewOpen = false, reviseOpen = false, reviewState = '', approvalPending = null;
let evidenceRequest = null, evidenceRetry = null;
function sameReviewEvidence(a, b) {
  return a.candidate?.commit === b.candidate?.commit && a.diff_hash === b.diff_hash
    && JSON.stringify(a.tests) === JSON.stringify(b.tests);
}
function reviewEvidenceChanged(report) {
  return !!review?.report?.candidate && !sameReviewEvidence(review.report, report);
}
function refreshReviewEvidence(report) {
  if (!coordinatorView || !reviewMode(report) || (!report.candidate && report.state !== 'completed')) return;
  if (review?.revision === snapshot.revision && review?.report.state === report.state) return;
  if (report.state !== 'completed' && reviewEvidenceChanged(report)) return;
  const key = JSON.stringify([snapshot.run_dir, report.state]);
  if (evidenceRequest || (evidenceRetry?.key === key && Date.now() < evidenceRetry.until)) return;
  loadReview(false);
}
function loadReview(activate = true) {
  if (!snapshot || roomStopped) return;
  const run = snapshot.run_dir, key = JSON.stringify([run, snapshot.report.state]);
  if (evidenceRequest) {
    if (evidenceRequest.run === run) evidenceRequest.activate ||= !!activate;
    return evidenceRequest.promise;
  }
  const delay = evidenceRetry?.key === key ? Math.min(evidenceRetry.delay * 2, 30000) : 2000;
  const pending = {run, activate:!!activate};
  evidenceRequest = pending;
  evidenceRetry = {key, delay, until:Date.now()+delay};
  pending.promise = request({kind:'evidence'}).then(next => {
    if (roomStopped || snapshot?.run_dir !== run) return;
    if (!pending.activate && snapshot.report.state !== 'completed'
        && (reviewEvidenceChanged(next.report) || !sameReviewEvidence(next.report, snapshot.report))) return;
    review = next;
    if (next.revision === snapshot.revision) evidenceRetry = null;
    if(coordinatorView)reviewSummary(snapshot.report);
    AC_I18N.bind($('review-caption'),()=>(review.report.candidate?acMessage("room.candidate_exact_captured_evidence", {value1:review.report.candidate.commit.slice(0,12)}):acMessage("room.no_candidate_is_available")));
    AC_I18N.replace($('test-results'),...review.test_output.map(t=>{const el=node('article',undefined,'test-result'+(!(t.passed??(t.exit_code===0&&!t.timed_out))?' failed':''));el.append(node('strong',()=>(acMessage("room.exit", {value1:(t.passed??(t.exit_code===0&&!t.timed_out))?'✓':'×',value2:t.task,value3:t.exit_code??acMessage("room.unknown"),value4:t.timed_out?acMessage("common.timeout"):''}))));if(t.stdout||t.stderr)el.append(node('pre',t.stdout+'\n'+t.stderr));return el;}));
    AC_I18N.replace($('diff'),...review.diff.split('\n').map(line=>node('span',line||' ','diff-line'+(line.startsWith('+')?' add':line.startsWith('-')?' remove':line.startsWith('@@')?' hunk':''))));
    if(review.truncated){$('diff').append(node('span','…','diff-line muted'),node('span',()=>acMessage("room.full_diff_cli",{command:'agentconductor diff "'+snapshot.run_dir+'"'}),'diff-line muted'));notice(()=>acMessage("room.diff_exceeds_the_inline_review_limit_use_the"));}
    if (pending.activate) changeTab('review');
    renderSnapshot();
  }).catch(error => {
    if (!roomStopped && snapshot?.run_dir === run && (pending.activate || delay === 2000)) notice(error.message,true);
  }).finally(() => { evidenceRequest = null; });
  return pending.promise;
}
function approvalInProgress(r) {
  const job = snapshot.job;
  if (approvalPending && (snapshot.run_dir !== approvalPending.run || r.state !== 'waiting_approval'
      || (approvalPending.id && job?.id === approvalPending.id && job.state !== 'running'))) {
    approvalPending = null;
  }
  return r.state === 'waiting_approval' && (!!approvalPending || (job?.kind === 'approve' && job.state === 'running'));
}
function renderReviewFooter(r) {
  const card = document.querySelector('#run-screen .room-card'), footer = $('review-footer');
  // The approved state keeps the footer: its primary button applies the approved changes (the old status box's action).
  const approved = coordinatorView && r.state === 'approved', done = coordinatorView && r.state === 'completed', active = coordinatorView && r.state === 'waiting_approval' || approved || done;
  if (r.state !== reviewState) { reviewState = r.state; reviewOpen = false; reviseOpen = false; }
  card.classList.toggle('review-only', active && !reviewOpen && !reviseOpen);
  card.classList.toggle('revising', active && reviseOpen && !reviewOpen);
  footer.hidden = !active;
  const approving = approvalInProgress(r);
  AC_PRESS.hold($('review-primary'), active && approving);
  if (!active) return;
  const note = footer.querySelector('.note');
  const noteKey = approving ? 'room.approval_pending_note'
    : snapshot.coordinator_busy || snapshot.repository_busy ? 'native.repository_action_finishing'
    : approved ? null : 'room.review_footer_note';
  note.hidden = done || noteKey === null;
  if (!note.hidden) AC_I18N.bind(note.firstElementChild, () => acMessage(noteKey));
  $('review-revise').disabled = approving;
  $('review-deny').hidden = approved || done; $('review-revise').hidden = approved;
  // GitHub #728: a finished run is the mock's: Request changes and View the finished result, in place of the title-bar button.
  if (done) { $('review-primary').dataset.mode = 'result'; AC_I18N.bind($('review-primary'), () => acMessage('room.result_view_done')); $('review-primary').disabled = $('show-result').hidden; return; }
  if (approved && reviewEvidenceChanged(r)) {
    $('review-primary').dataset.mode = 'open';
    AC_I18N.bind($('review-primary'), () => acMessage('room.review_open_changes'));
    $('review-primary').disabled = !idle();
    return;
  }
  if (approved) { $('review-primary').dataset.mode = 'merge'; AC_I18N.bind($('review-primary'), () => $('merge').textContent); $('review-primary').disabled = $('merge').disabled; return; }
  $('review-primary').disabled = approving;
  const approvable = !$('approve').disabled;
  $('review-primary').dataset.mode = approving ? 'approving' : approvable ? 'approve' : 'open';
  AC_I18N.bind($('review-primary'), () => acMessage(approving ? 'room.approving' : approvable ? 'room.approve' : 'room.review_open_changes'));
  $('review-deny').disabled = approving || $('reject').disabled;
}
function wireReviewFooter() {
  $('review-deny').onclick = () => $('reject').click();
  $('review-revise').onclick = () => { reviseOpen = true; renderReviewFooter(snapshot.report); $('feedback').focus(); };
  $('review-primary').onclick = () => {
    if ($('review-primary').dataset.mode === 'approve') { $('approve').click(); return; }
    if ($('review-primary').dataset.mode === 'merge') { $('merge').click(); return; }
    if ($('review-primary').dataset.mode === 'result') { $('show-result').click(); return; }
    reviewOpen = true; changeTab('review'); renderReviewFooter(snapshot.report); loadReview();
  };
}

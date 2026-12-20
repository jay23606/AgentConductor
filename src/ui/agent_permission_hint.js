// GitHub #1367: before the agent dialog saves, say when these arguments would block coordinator chat.
(() => {
  let timer = 0, seq = 0;
  const $ = id => document.getElementById('start-' + id);
  const json = text => { try { return text.trim() ? JSON.parse(text) : null; } catch { return undefined; } };
  async function check() {
    const n = ++seq, hint = $('agent-permission-hint'), parser = $('provider')?.value, args = json($('args')?.value || '');
    if (!hint) return;
    if (!$('agent-dialog').open || !['claude', 'codex'].includes(parser) || !Array.isArray(args)) { hint.hidden = true; return; }
    const readOnly = json($('read-only-args').value);
    try {
      const answer = await window.acRequest({kind: 'permission_preview', id: $('agent-id').value.trim() || parser, parser, executable: $('executable').value.trim(), args,
        callback: $('claude-callback').checked, read_only_args: Array.isArray(readOnly) ? readOnly : null});
      if (n !== seq) return;
      const why = answer.blocked;
      AC_I18N.bind(hint, () => why ? acMessage('startup.agent_permission_warning', {reason: why}) : '');
      hint.hidden = !why;
    } catch { if (n === seq) hint.hidden = true; }
  }
  const later = () => { clearTimeout(timer); timer = setTimeout(check, 250); };
  for (const type of ['input', 'change']) document.addEventListener(type, e => { if (e.target.closest?.('#start-agent-dialog')) later(); });
  // The dialog fills its fields without input events when it opens.
  const watch = () => { const dialog = $('agent-dialog'); if (dialog) new MutationObserver(later).observe(dialog, {attributes: true, attributeFilter: ['open']}); };
  if (document.readyState === 'loading') addEventListener('DOMContentLoaded', watch); else watch();
})();

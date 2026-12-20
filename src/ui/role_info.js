// GitHub #1359: an "i" button beside each role name opens that role's description; one popup is reused (quota_ring.js pattern).
window.acRoleInfo = (() => {
  let popup = null, openRole = null, opener = null;
  const TEXT = { analysis: 'startup.role_info_analysis', design: 'startup.role_info_design', development: 'startup.role_info_development', verification: 'startup.role_info_verification', testing: 'startup.role_info_testing', documentation: 'startup.role_info_documentation', knowledge: 'startup.role_info_knowledge' };
  const el = (tag, cls, value) => { const e = document.createElement(tag); if (cls) e.className = cls; if (value !== undefined) e.textContent = value; return e; };
  function close(focus) { if (!popup || popup.hidden) return; popup.hidden = true; opener?.setAttribute('aria-expanded', 'false'); const back = opener; openRole = opener = null; if (focus) back?.focus(); }
  function place(button) {
    const r = button.getBoundingClientRect();
    popup.style.left = Math.round(Math.min(innerWidth - popup.offsetWidth - 12, Math.max(12, r.right + 8))) + 'px';
    popup.style.top = Math.round(Math.min(innerHeight - popup.offsetHeight - 12, Math.max(12, r.top - 6))) + 'px';
  }
  function build() {
    popup = el('div', 'usage-popover role-info-popover'); popup.id = 'role-info-popover'; popup.setAttribute('role', 'dialog'); popup.hidden = true;
    const heading = el('div', 'usage-heading'), title = el('strong', 'role-info-title'), x = el('button', 'usage-close', '×'); x.type = 'button';
    title.id = 'role-info-title'; popup.setAttribute('aria-labelledby', title.id);
    AC_I18N.bind(x, () => acMessage('startup.role_info_close'), 'aria-label');
    heading.append(title, el('span', 'sp'), x); popup.append(heading, el('p', 'role-info-text'));
    x.onclick = () => close(true);
    document.addEventListener('keydown', e => { if (e.key === 'Escape' && openRole) { e.preventDefault(); close(true); } });
    document.addEventListener('click', e => { if (openRole && !popup.contains(e.target) && !opener?.contains(e.target)) close(false); });
    document.body.append(popup);
  }
  // label: () => the role's display name. Returns the button for the role name cell.
  function button(role, label) {
    if (opener && !opener.isConnected) close(false); // the role table was redrawn
    const b = el('button', 'role-info', 'i'); b.type = 'button'; b.dataset.role = role;
    b.setAttribute('aria-controls', 'role-info-popover'); b.setAttribute('aria-expanded', 'false');
    AC_I18N.bind(b, () => acMessage('startup.role_info_open', { role: label() }), 'aria-label');
    b.onclick = () => {
      if (openRole === role && opener === b) { close(false); return; }
      if (!popup) build(); close(false); window.acQuotaRing?.close(false);
      openRole = role; opener = b; b.setAttribute('aria-expanded', 'true');
      AC_I18N.bind(popup.querySelector('.role-info-title'), label);
      AC_I18N.bind(popup.querySelector('.role-info-text'), () => acMessage(TEXT[role]));
      popup.hidden = false; place(b); popup.querySelector('.usage-close').focus();
    };
    return b;
  }
  return { button, close };
})();

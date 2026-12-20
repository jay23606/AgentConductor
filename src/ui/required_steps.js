// #1357: use the same rules to mark fields and to guard user-directed navigation.
function requiredSteps({q,draft,composing,completed}) {
  const messages = new Map(), fields = new WeakMap(), attempted = new Set();
  const workspace = [
    ['name','startup.required_workspace_name',input=>!input.value.trim()||[...input.value].length>80||/[\x00-\x1f\x7f-\x9f]/.test(input.value)],
    ['repository','startup.required_project_folder',input=>!input.value.trim()],
    ['goal','startup.required_goal',input=>!input.value.trim()||new TextEncoder().encode(input.value).length>16384],
    ['coordinator','startup.required_coordinator',input=>!draft()?.profiles.some(profile=>profile.id===input.value)],
  ];
  const taskFields = [
    ['id','startup.required_task_id'],
    ['agent','startup.required_task_agent'],
    ['prompt','startup.required_task_prompt'],
    ['paths','startup.required_task_paths'],
    ['test_command','startup.required_task_test',input=>{
      try {
        const args=JSON.parse(input.value);
        return !Array.isArray(args)||typeof args[0]!=='string'||!args[0].trim()||args.some(arg=>typeof arg!=='string');
      } catch { return true; }
    }],
  ];
  const empty = input=>!input.value.trim();
  let badRepository=null;
  function choice(input) {
    return window.acChoices?.buttonFor(input)||input;
  }
  function describe(input,hint) {
    const ids=new Set((input.getAttribute('aria-describedby')||'').split(/\s+/).filter(Boolean));
    ids.add(hint.id);
    if(input.getAttribute('aria-describedby')!==[...ids].join(' '))input.setAttribute('aria-describedby',[...ids].join(' '));
  }
  function decorate(input,label,key) {
    if(fields.has(input))return fields.get(input);
    const mark=document.createElement('span');
    mark.className='required-mark';
    mark.textContent=' *';
    mark.setAttribute('aria-hidden','true');
    label?.append(mark);
    const hint=document.createElement('p');
    hint.id=input.id+'-required';
    hint.className='required-hint';
    hint.hidden=true;
    const anchor=input.closest('.repository-row,.coordinator-pair,.goal-field,.ac-selection-control')||input;
    anchor.after(hint);
    AC_I18N.bind(hint,()=>acMessage(key));
    input.setAttribute('aria-required','true');
    describe(input,hint);
    fields.set(input,hint);
    return hint;
  }
  function checkField(input,label,key,bad,reveal) {
    const hint=decorate(input,label,key), visible=choice(input);
    for(const field of new Set([input,visible])){
      if(field.getAttribute('aria-invalid')!==String(bad))field.setAttribute('aria-invalid',String(bad));
      describe(field,hint);
    }
    if(hint.hidden===(bad&&reveal))hint.hidden=!(bad&&reveal);
    return bad ? visible : null;
  }
  function workspaceFields(reveal) {
    return workspace.map(([id,key,invalid])=>{
      const input=q(id);
      return checkField(input,input.labels?.[0],key,invalid(input)||(id==='repository'&&input.value===badRepository),reveal);
    }).find(Boolean);
  }
  function planFields(reveal) {
    let first;
    for(const card of q('tasks').children){
      for(const [key,message,invalid=empty] of taskFields){
        const input=card.querySelector('[data-key="'+key+'"]');
        if(!input)continue;
        const bad=checkField(input,input.labels?.[0],message,invalid(input),reveal);
        first ||= bad;
      }
    }
    return first;
  }
  function teamField() {
    const config=draft(), ids=new Set(config?.profiles.map(profile=>profile.id));
    const missing=Object.values(config?.roles||{}).flat()
      .map(entry=>typeof entry==='string'?entry:entry.agent)
      .filter(agent=>agent&&!ids.has(agent));
    const note=q('roles-missing');
    note.hidden=!missing.length;
    const signature=[...new Set(missing)].join(', ');
    if(messages.get(note)!==signature){
      messages.set(note,signature);
      AC_I18N.bind(note,()=>signature?acMessage('startup.reassign_the_agents_marked_in_red_they_are')+signature:'');
    }
    if(!signature)return null;
    note.tabIndex=-1;
    return note;
  }
  const check={workspace:workspaceFields,team:teamField,review:planFields};
  function render() {
    if(!draft()||composing())return;
    if(completed()){
      for(const node of document.querySelectorAll('.required-hint'))node.hidden=true;
      return;
    }
    for(const [step,inspect] of Object.entries(check))inspect(attempted.has(step));
  }
  function allow(steps,reveal) {
    if(completed())return true;
    if(!draft()||composing())return false;
    for(const step of steps){
      attempted.add(step);
      const first=check[step](true);
      if(!first)continue;
      reveal(step);
      const detail=first.closest('details.startup-task');
      if(detail)detail.open=true;
      first.focus();
      return false;
    }
    return true;
  }
  q('repository').addEventListener('input',()=>{badRepository=null;});
  document.addEventListener('compositionend',render);
  return {render,allow,markRepositoryInvalid(value){badRepository=value;render();}};
}

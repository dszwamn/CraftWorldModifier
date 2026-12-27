// Exercise the same Rust-backed test slot from independent editing dialogs.
window.checkTrialFlow=async({button,host,before,after,count,check,wait,fits})=>{
  const q=s=>document.querySelector(s),ss=k=>q('#ss-'+k);
  const ready=async msg=>{
    await wait(()=>ss('back')&&!ss('back').disabled,msg);
    check(!ss('message').classList.contains('gold')&&fits(),msg+' '+ss('message').textContent);
  };
  const digest=()=>q('#ss-table [data-focus] code')?.title;
  check(!button.disabled&&!button.hidden&&!q('#ss-panel'),'opt in only');
  button.click();await ready('create independent slot');
  check(host.inert&&digest()===before&&ss('restore').disabled,'untouched original');
  for(const stage of [0,1]){
    if(stage){ss('next').click();await ready('apply');check(digest()===after,'exact preview bytes');}
    ss('inspect').click();await ready('read from work file');
    check(q('#sc-back')&&document.querySelectorAll('[data-sc-state="'+(1-stage)+'"]').length===count&&fits(),
      'verified changes at '+stage+' '+q('#sc-totals')?.textContent);
    q('#sc-back').click();
  }
  ss('undo').click();await ready('undo');
  check(digest()===before&&ss('next').textContent==='重做一步','original restored');
  ss('back').click();
  check(!q('#ss-panel')&&!host.inert&&button.isConnected&&fits(),'return to confirmed plan');
};

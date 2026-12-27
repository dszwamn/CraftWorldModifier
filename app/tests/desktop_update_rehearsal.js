// Read local update metadata only. Opening the page must not check the network.
(()=>{
 if(window!==window.top)return;
 const result={ok:false,checks:0};
 const check=(ok,message)=>{if(!ok)throw Error(message);result.checks++;};
 document.addEventListener('DOMContentLoaded',async()=>{
  try{
    navigate('tools','updates');
    const q=s=>document.querySelector(s);
    const status=await window.__TAURI__.core.invoke('get_update_info');
    const start=performance.now();
    while(!q('#main').innerText.includes('v'+status.current_version)){
      if(performance.now()-start>9000)throw Error('missing current version '+q('#main').innerText.slice(0,163));
      await new Promise(r=>setTimeout(r,35));
    }
    check(!q('[data-update-trial],#update-trial-action'),'debug controls');
    check(q('#update-status').innerText.includes('尚未联网'),'unexpected network action');
    if(!status.trust?.configured){
      check(q('[data-v2=stage-update]').disabled,'untrusted stage permitted');
      check(q('[data-v2=apply-staged-update]').disabled,'untrusted update permitted');
    }
    check(q('[data-update-view-root] h2').innerText.includes(window.__CTW_LIVE_VERSION),'wrong build');
    check(!window.__CTW_ERRORS?.length,'script error');
    Object.assign(result,{ok:true,version:status.current_version,trusted:!!status.trust?.configured});
  }catch(e){result.error=String(e.message||e);}
  document.title='CTW_TEST_RESULT:'+JSON.stringify(result);
 },{once:true});
})();

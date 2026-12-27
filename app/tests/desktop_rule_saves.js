// Only inspect the real UI and registration in an isolated desktop profile.
(() => {
  if(window!==window.top)return;
  const result={ok:false,checks:0};
  const q=s=>document.querySelector(s),all=s=>Array.from(document.querySelectorAll(s));
  const check=(ok,title)=>{if(!ok)throw Error(title);result.checks++;};
  const ready=async()=>{
    const start=performance.now();
    while(!window.CTWLive||!window.__TAURI__?.core?.invoke){
      if(performance.now()-start>14000)throw Error('desktop init');
      await new Promise(resolve=>setTimeout(resolve,60));
    }
  };
  async function run(){
    await ready();
    window.navigate('basics','rules');await CTWLive.refresh();
    check(!q('#rt-save,#rs-use,[data-rule-trial]'),'retired export entry');
    check(all('.inline-lock .switch').length===8,'inline locks on old route');
    check(!q('[data-go="basics"][data-view="rules"]'),'no extra tab');
    check(q('#live-xp-balance')&&q('#v2-gold-direct-target'),'legacy quick adjustments');
    window.navigate('basics');await CTWLive.refresh();
    check(q('#gold-target')&&q('[data-xp-detail]'),'live adjustments');
    check(!q('#rs-export,#rt-save,[data-rule-trial]'),'no save trial on main page');
    check(!window.__CTW_ERRORS?.length,'frontend errors');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,240);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();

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
    for(const name of ['rule_trial_catalog','run_rule_trial','preview_save_rules','replay_timer_readings',
                      'preview_backpack_capacity','preview_game_speed','compare_shop_copy_budget']){
      let reason='';
      try{await window.__TAURI__.core.invoke(name,{});}catch(error){reason=String(error);}
      check(/not found|unknown command/i.test(reason),name+' '+reason);
    }
    for(const [page,view] of [['basics',''],['world',''],['world','rates'],['world','pandora'],['magic','portals']]){
      window.navigate(page,view);await CTWLive.refresh();
      check(!q('[data-rule-trial],[data-trial],#pt-track'),page+' controls');
      check(!q('#main').innerText.includes('试算'),page+' captions');
    }
    check(!window.CTWRuleTrial&&!window.CTWRuleSaves,'standalone modules');
    check(!window.__CTW_ERRORS?.length,'frontend errors');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,240);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();

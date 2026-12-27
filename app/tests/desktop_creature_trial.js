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
    window.navigate('creatures');await window.CTWLive.refresh();
    check(all('[data-vital-lock]').length===2,'resident controls');
    for(const tab of ['怪物','其他','矮人','宠物']){
      q('[data-creature-tab="'+tab+'"]').click();
      await window.CTWLive.refresh();
      check(!q('#main').innerText.includes('试算'),'no simulation in '+tab);
      check(!q('[data-rule-trial],[data-scene-review="creatures"],#scene-review'),'no trial dialog');
      if(tab==='宠物'){
        check(q('[data-go="creatures"][data-view="pets"].active')&&q('[data-pet-panel]'),'pets selected');
        check(!q('[data-vital-lock],[data-v2="creature-operations"]'),'no resident actions in pets');
      }
    }
    q('[data-go="creatures"][data-view=""]').click();await CTWLive.refresh();
    check(q('[data-creature-tab="矮人"].active')&&all('[data-vital-lock]').length===2,'return');
    check(!window.__CTW_ERRORS?.length,'frontend errors');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,240);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();

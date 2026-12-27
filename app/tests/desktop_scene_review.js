(() => {
  if(window!==window.top)return;
  const q=s=>document.querySelector(s),el=k=>q('#sr-'+k),result={ok:false,checks:0};
  const msg=()=>el('status')?.textContent||'';
  const check=(v,m)=>{if(!v)throw Error(m+' '+msg());result.checks++;};
  const wait=async(f,m)=>{const t=performance.now();while(!f()){if(performance.now()-t>18000)throw Error(m+' '+msg());await new Promise(r=>setTimeout(r,65));}};
  const ready=async()=>{await wait(()=>el('reload')&&!el('reload').disabled,'read');check(!el('read').disabled,'scene');};
  const fits=()=>[q('.dialog'),el('body'),el('form'),el('tabs')].every(v=>v.scrollWidth<=v.clientWidth+1)&&q('.dialog').clientHeight>=q('.dialog').scrollHeight-1;
  async function run(){
    await wait(()=>window.CTWLive&&window.__TAURI__?.core?.invoke,'init');
    window.navigate('world','director');await window.CTWLive.refresh();
    q('[data-v2="preview-director"]').click();
    await wait(()=>!q('[data-v2="preview-director"]').disabled,'layout');
    if(q('[data-scene-review="waves"]:enabled')){
      q('[data-scene-review="waves"]').click();
      await wait(()=>q('[data-site-focus]'),'sites');
      result.sites=q('#site-list').innerText;
      q('[data-site-focus]').click();
    }
    window.navigate('tools','diagnostics');await window.CTWLive.refresh();
    q('[data-scene-review="quests"]').click();await ready();
    result.quests=el('summary').textContent;
    check(el('body').querySelectorAll('tbody tr').length>0,'quests');
    el('read').click();await ready();
    check(el('diff').getAttribute('aria-pressed')==='true'&&fits(),'signed comparison');
    check(!q('[data-sr-plan]')&&!q('#sr-transfer'),'no detached simulation');
    check(!window.__CTW_ERRORS.length,'errors');result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,240);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();

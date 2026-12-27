// An older standalone shop archive and a different installed catalog.
(() => {
  'use strict';
  if (window !== window.top) return;
  const q=s=>document.querySelector(s), el=k=>q('#xb-'+k);
  const result={ok:false,checks:0};
  const message=()=>el('status')?.textContent||'';
  const check=(v,m)=>{if(!v)throw Error(m+' '+message());result.checks++;};
  async function wait(fn,label){
    const started=performance.now();
    while(!fn()){
      if(performance.now()-started>16000)throw Error(label+' '+message());
      await new Promise(done=>setTimeout(done,75));
    }
  }
  async function run(){
    await wait(()=>window.CTWLive&&window.__TAURI__?.core?.invoke,'boot');
    window.navigate('tools','data');
    await window.CTWLive.refresh();
    await wait(()=>q('[data-xml-bundle]'),'bundle');
    q('[data-xml-bundle]').click();
    const click=async k=>{
      check(!el(k).disabled,'available '+k);
      el(k).click();
      await wait(()=>!el('open').disabled,'action '+k);
    };
    await click('open');
    check(message().includes('本机文件已变化')&&el('status').classList.contains('gold'),'old source');
    check(el('total').textContent==='1 类 · 1 份 XML'&&el('export').disabled&&!el('recover').disabled,'archive controls');
    q('#xb-list summary').click();
    check(q('.xb-diff').textContent.includes('ore'),'retained differences');
    await click('review');
    check(message().includes('本机核对未通过')&&el('export').disabled&&!el('recover').disabled,'strict recheck');
    await click('recover');
    check(message().includes('已另存 1 份原件')&&message().includes('本机文件已变化'),'separate recovery');
    check(!window.__CTW_ERRORS?.length,'script errors');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,240);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();

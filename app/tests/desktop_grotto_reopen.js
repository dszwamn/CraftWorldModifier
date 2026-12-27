// The actual retained project is re-read from a temporary directory. Then a
// controlled follow-up changes two protected sides, one beyond the perimeter.
(() => {
  'use strict';
  if(window!==window.top)return;
  const q=s=>document.querySelector(s),all=s=>[...document.querySelectorAll(s)];
  const hint=()=>q('#sp-status')?.textContent||'';
  const result={ok:false,checks:0};
  function check(ok,why){
    if(!ok)throw Error(why+' '+hint());
    result.checks++;
  }
  async function wait(fn,why){
    const start=performance.now();
    while(!fn()){
      if(performance.now()-start>24000)throw Error(why+' '+hint());
      await new Promise(resolve=>setTimeout(resolve,60));
    }
  }
  function change(id,value){
    const el=q('#sc-'+id);el.value=value;
    el.dispatchEvent(new Event(id==='find'?'input':'change',{bubbles:true}));
  }
  const fit=()=>['#save-project','#sp-later','#sp-later .sp-filters','#sp-later table'].every(s=>{
    const el=q(s);return el&&el.scrollWidth<=el.clientWidth+1;
  });
  async function run(){
    const {count,selected,sha,targets}=window.__grotto;
    const data=new Uint8Array(window.__fixtureBytes.length/2);
    for(let i=0;i<data.length;i++)data[i]=parseInt(window.__fixtureBytes.slice(2*i,2*i+2),16);
    delete window.__fixtureBytes;
    await wait(()=>window.CTWLive&&window.__TAURI__?.core?.invoke,'init');
    window.navigate('saves');
    await wait(()=>q('[data-retained-project]:enabled'),'archive entry');
    q('[data-retained-project]').click();
    await wait(()=>q('#sp-choose:enabled'),'choose');
    q('#sp-choose').click();
    await wait(()=>q('#sp-choose:enabled'),'open');
    const text=q('#sp-summary').innerText;
    check(text.includes(sha)&&text.includes('手选对象 '+selected+' 条')&&text.includes('保留洞穴 '+count+' 层'),'rebuild');
    q('#sp-rehearse').click();
    await wait(()=>q('#sp-choose:enabled'),'rollback');
    check(hint().includes('逐字节一致'),'rollback');
    q('#sp-inspect').click();
    await wait(()=>q('#sc-back')||q('#sp-choose:enabled'),'direct');
    check(q('#sc-back')&&q('#sc-cave').hidden&&q('#sc-zone').hidden,'ordinary view');
    change('kind','boundary');
    check(q('#sc-totals').innerText.includes(String(targets))&&q('#sc-hint').innerText.includes('变化 0 层'),'actual targets only');
    change('kind','grotto');
    check(!q('#sc-cave').hidden&&q('#sc-zone').hidden&&q('#sc-state').hidden&&fit(),'dedicated filter');
    check(q('#sc-cave').value==='all'&&q('#sc-totals').innerText.includes('未变 '+count),'all retained');
    const positions=new Set();
    for(;;){
      for(const row of all('[data-sc-kept]')){
        const [layer,coord,from,to,status]=[...row.cells].map(c=>c.innerText);
        if(status!=='未变'||from!==to||!from||from==='空')throw Error('wrong retained material');
        positions.add(layer+'/'+coord);
      }
      if(q('#sc-next').disabled)break;
      q('#sc-next').click();
    }
    check(positions.size===count,'exact positions across pages');
    q('#sc-back').click();
    const dt=new DataTransfer();
    dt.items.add(new File([data],'later.sav'));
    q('#sp-later-file').files=dt.files;
    q('#sp-later-file').dispatchEvent(new Event('change',{bubbles:true}));
    await wait(()=>q('#sc-back')||q('#sp-choose:enabled'),'changed grid');
    check(q('#sc-back')&&q('#sc-totals').innerText.includes('清单外变化 2'),'no double count');
    change('kind','grotto');
    check(q('#sc-cave').value==='changed'&&all('[data-sc-kept]').length===2,'two cave changes');
    const removed=q('[data-sc-kept="1"]'),changed=q('[data-sc-kept="2"]');
    check(removed&&removed.cells[4].innerText==='空'&&removed.cells[3].innerText===removed.cells[2].innerText,'one missing');
    check(changed&&changed.cells[4].innerText!=='空'&&changed.cells[4].innerText!==changed.cells[2].innerText,'one replaced');
    result.removed=removed.cells[1].innerText;result.changed=changed.cells[1].innerText;
    change('find',result.removed);
    check(all('[data-sc-kept]').length===1&&q('[data-sc-kept="1"]'),'coordinate filter');
    change('find','');change('cave','2');
    check(all('[data-sc-kept]').length===1&&q('[data-sc-kept="2"]')&&fit(),'changed-only filter');
    change('kind','boundary');
    check(q('#sc-cave').hidden&&!q('#sc-zone').hidden&&q('#sc-hint').innerText.includes('变化 2 层'),'return to boundary');
    change('kind','all');
    check(q('#sc-cave').hidden&&q('#sc-zone').hidden&&!q('#sc-state').hidden,'return to all');
    check(!window.__CTW_ERRORS?.length,'uncaught errors');
    result.retained=count;result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,300);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();

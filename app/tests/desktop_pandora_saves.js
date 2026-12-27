// IPC against isolated, complete save folders. No polling of the game is required.
(()=>{
  if(window!==window.top)return;
  const q=s=>document.querySelector(s),el=k=>q('#ps-'+k);
  const result={ok:false,checks:0},say=()=>el('status')?.textContent||'';
  const check=(v,m)=>{if(!v)throw Error(m+' '+say());result.checks++;};
  const wait=async(f,m)=>{const t=performance.now();while(!f()){if(performance.now()-t>75000)throw Error(m+' '+say());await new Promise(r=>setTimeout(r,60));}};
  const fits=()=>[q('.dialog'),el('pane'),...q('#pandora-saves').querySelectorAll('.ps-tools,.btn')].every(e=>e.scrollWidth<=e.clientWidth+1)&&q('.dialog').scrollHeight<=q('.dialog').clientHeight+1;
  const input=n=>{el('target').value=n;el('target').dispatchEvent(new Event('input',{bubbles:true}));};
  async function run(){
    await wait(()=>window.CTWLive&&window.__TAURI__?.core?.invoke,'boot');
    window.navigate('world','pandora');await window.CTWLive.refresh();
    q('[data-pt-disk]').click();
    await wait(()=>el('world')&&!el('world').disabled,'catalog');
    const total=el('world').options.length-1;
    check(total>0&&!el('rows').children.length&&el('read').disabled&&!el('run'),'no implicit scan');
    el('find').click();check(!el('stop').hidden&&el('find').disabled,'scanning');el('stop').click();
    await wait(()=>el('stop').hidden,'stopped');
    check(say().includes('已停止')&&el('rows').children.length<=1,'single in-flight read only');
    el('find').click();
    await wait(()=>!el('find').disabled,'scan all');
    const rows=Array.from(el('rows').children);
    check(fits()&&rows.length===total&&say().includes('读取 '+total+' 份'),'observations');
    result.files=total;result.summary=el('summary').textContent;
    check(!el('target')&&!el('run')&&!q('[data-ps-use]'),'read only');
    el('world').selectedIndex=1;
    el('world').dispatchEvent(new Event('change',{bubbles:true}));
    el('read').click();await wait(()=>!el('read').disabled,'single');
    check(el('rows').children.length===1,'reset');
    check(!window.__CTW_ERRORS?.length,'no page errors');
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,230);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();

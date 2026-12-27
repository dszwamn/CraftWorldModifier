// Only the independent two-tree archive remains in the test picker.
(() => {
  'use strict';
  if(window!==window.top)return;
  const q=s=>document.querySelector(s),all=s=>[...document.querySelectorAll(s)];
  const b=k=>q('#sp-'+k),status=()=>b('status')?.textContent||'';
  const result={ok:false,checks:0};
  const check=(v,msg)=>{if(!v)throw Error(msg+' '+status());result.checks++;};
  const wait=async(fn,msg)=>{
    const start=performance.now();
    while(!fn()){
      if(performance.now()-start>30000)throw Error(msg+' '+status());
      await new Promise(resolve=>setTimeout(resolve,75));
    }
  };
  const fits=()=>{const d=q('.dialog');return d.scrollWidth<=d.clientWidth+1&&d.scrollHeight<=d.clientHeight+1;};
  async function run(){
    const t=window.__slotReopen;
    await wait(()=>window.CTWLive&&window.__TAURI__?.core?.invoke,'init');
    window.navigate('saves');
    await wait(()=>q('[data-retained-project]:enabled'),'archive entry');
    q('[data-retained-project]').click();
    await wait(()=>q('#sp-choose:enabled'),'picker');
    check(b('slot').hidden&&b('rehearse').disabled,'no automatic preview');
    b('choose').click();
    await wait(()=>q('#sp-choose:enabled'),'open preserved archive');
    const details=b('summary').textContent;
    check(details.includes(t.file)&&details.includes(t.slot+' 整槽 '+t.files.length+' 份文件'),'world and slot');
    check(details.includes(t.source)&&details.includes(t.copy)&&details.includes('库存 1 项'),'both fingerprints');
    check(b('rehearse').textContent==='演练整槽回退'&&!b('rehearse').disabled,'whole slot rehearsal');
    check(!b('slot').hidden&&b('slot').textContent==='整槽文件…'&&b('slot-view').hidden&&fits(),'compact');
    b('slot').click();
    check(!b('slot-view').hidden&&b('slot-options').hidden&&b('slot-actions').hidden,'no second source lookup');
    check(JSON.stringify(all('#sp-slot-table tr td:first-child').map(td=>td.textContent))===JSON.stringify(t.files),'file list');
    check(all('#sp-slot-table [data-target]').length===1&&q('#sp-slot-table [data-target] td').textContent===t.file,'only selected world');
    check(fits()&&b('choose').disabled&&b('inspect').disabled,'constrained view');
    const ss=k=>q('#ss-'+k);
    const ready=async(label)=>{
      await wait(()=>ss('back')&&!ss('back').disabled,label);
      check(!ss('message').classList.contains('gold')&&fits(),label+' '+ss('message').textContent);
    };
    check(!b('slot-trial').disabled,'test slot available without live source');
    b('slot-trial').click();
    await ready('create');
    const sha=()=>q('#ss-table [data-focus] code')?.title;
    check(sha()===t.source&&ss('undo').disabled&&ss('restore').disabled&&ss('apply').hidden,'working file untouched');
    check(!ss('next').disabled&&ss('next').textContent==='应用下一步','first action');
    const working=ss('working').textContent;
    ss('next').click();
    check(ss('back').disabled&&ss('next').disabled,'no concurrent action');
    await ready('apply');
    check(sha()===t.copy&&ss('next').disabled&&!ss('undo').disabled,'applied digest');
    ss('files').click();
    check(all('#ss-table tr').length===t.files.length&&q('#ss-table [data-focus] td').textContent===t.file,'all companions');
    check(all('#ss-table [data-focus] code').map(o=>o.title).join()===t.source+','+t.copy,'before and after');
    ss('back').click();
    check(!b('slot-view').hidden&&fits(),'return to exact source');
    b('slot-back').click();
    b('sessions').click();
    await ready('list');
    check(all('[data-session]').length===1&&!ss('pick').hidden,'persistent entry');
    q('[data-session]').click();
    await ready('reopen');
    check(sha()===t.copy&&ss('working').textContent===working,'cursor retained');
    ss('undo').click();await ready('undo');
    check(sha()===t.source&&ss('next').textContent==='重做一步','undo');
    ss('next').click();await ready('redo');
    check(sha()===t.copy,'redo');
    ss('restore').click();await ready('restore');
    check(sha()===t.source&&ss('message').textContent.includes('还原'),'restore after redo');
    ss('back').click();
    check(b('slot-view').hidden&&!b('rehearse').disabled&&fits(),'reopen preserved earlier review');
    b('rehearse').click();
    check(b('slot').disabled&&b('choose').disabled,'rollback in progress');
    await wait(()=>q('#sp-choose:enabled'),'rollback');
    check(status().includes('还原整槽')&&status().includes(t.files.length+' 份文件均逐字节一致')&&
      status().includes('未验证游戏载入')&&fits(),'all files verified');
    b('inspect').click();
    await wait(()=>q('#sc-back')||q('#sp-choose:enabled'),'inspect');
    check(q('#sc-back')&&all('[data-sc-state="0"]').length===1&&all('[data-sc-state]').length===1,'only one planned change');
    q('#sc-back').click();
    check(!b('rehearse').disabled&&!b('compare').disabled&&!b('slot').hidden&&fits(),'state after inspection');
    check(!window.__CTW_ERRORS?.length,'no errors');
    result.file=t.file;result.files=t.files;result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,350);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();

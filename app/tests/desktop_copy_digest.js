// Check two independent exports using known bytes and real UI handlers. All exports live in a temporary profile.
(() => {
  'use strict';
  if(window!==window.top) return;
  const q=s=>document.querySelector(s),all=s=>Array.from(document.querySelectorAll(s)),b=k=>q('#'+prefix+'-'+k);
  let prefix='ic';
  const result={ok:false,checks:0};
  const message=()=>b('status')?.textContent||'';
  const check=(v,msg)=>{if(!v) throw Error(msg);result.checks++;};
  const wait=async(fn,msg)=>{
    const start=performance.now();
    while(!fn()){
      if(performance.now()-start>15000) throw Error(msg+' '+message());
      await new Promise(resolve=>setTimeout(resolve,70));
    }
  };
  const close=()=>q('.dialog [data-action="close-dialog"]').click();
  const fits=()=>{const d=q('.dialog');return d.scrollWidth<=d.clientWidth+1 && d.scrollHeight<=d.clientHeight+1;};
  async function run(){
    await wait(()=>window.CTWLive && window.__TAURI__?.core?.invoke,'init');
    const invoke=window.__TAURI__.core.invoke;
    const catalog=await invoke('get_save_manager_catalog');
    const read=s=>invoke('get_offline_save_data',{profile:s.profile,slot:s.slot,include_zero:true});
    const {profile,slot,id,qty,source,expected}=window.__hashTest;
    const bytes=new Uint8Array(window.__fixtureBytes.length/2);
    for(let n=0;n<bytes.length;n++)bytes[n]=parseInt(window.__fixtureBytes.slice(n*2,n*2+2),16);
    delete window.__fixtureBytes;
    const index=catalog.slots.findIndex(s=>s.profile===profile&&s.slot===slot);
    check(index>=0,'test profile');
    const slotRow=catalog.slots[index];
    const disk=await read(slotRow);
    check(disk.file==='game1.sav'&&disk.sha256===source&&disk.size===bytes.length,'selected disk source');
    const inv=await invoke('preview_inventory_copy',{source:{profile,slot,file:disk.file,sha256:source},
      changes:[{id,before:disk.entries[0].quantity,after:qty}]});
    check(inv.ok&&inv.project.copy_sha256===expected,'known inventory digest');
    const upload=(k,data,name)=>{
      const dt=new DataTransfer();
      dt.items.add(new File([data],name));
      b(k).files=dt.files;
      b(k).dispatchEvent(new Event('change',{bubbles:true}));
    };
    window.navigate('saves');
    await window.CTWLive.refresh();
    await wait(()=>q('[data-live-slot="'+index+'"]'),'slot list');
    q('[data-live-slot="'+index+'"]').click();
    window.navigate('saves','inventory');
    await wait(()=>q('[data-inv-open="disk"]:enabled'),'disk editor');
    const bad=bytes.slice();bad[bad.length-1]^=1;
    for(const kind of ['inventory','tech']){
      prefix=kind==='tech'?'sp':'ic';
      q('[data-offline-tab="'+kind+'"]').click();
      q('[data-inv-open="disk"]').click();
      await wait(()=>b('import')&&!b('import').disabled,'open '+kind);
      check(b('verify').disabled,'no preview '+kind);
      upload('file',JSON.stringify(inv.project),'inventory-project.json');
      await wait(()=>message().includes('已导入'),'import '+kind);
      if(kind==='inventory')b('check').click();
      await wait(()=>!b('export').disabled,'preview '+kind);
      check(!b('verify').disabled&&fits(),'preview fit');
      for(const [v,msg] of [[bytes.subarray(1),'文件长度'],[bad,'文件与预览不一致'],[bytes,'SHA-256 与当前']]){
        upload('copy-file',v,'sample.sav');
        await wait(()=>message().includes(msg)&&!b('verify').disabled,'verify '+msg);
        check(!b('export').disabled&&fits(),'check fit');
      }
      b('export').click();
      await wait(()=>message().includes('已导出')&&!b('verify').disabled,'export');
      check(b('export').disabled,'no duplicate exports');
      upload('copy-file',bytes,'renamed.sav');
      await wait(()=>message().includes('已核对 renamed.sav')&&!b('verify').disabled,'check exported');
      check(b('export').disabled&&message().includes('游戏加载未验证'),'recheck not export');
      if(kind==='tech'){
        const [pos,initial,other,before]=window.__hashTest.fields;
        const inspect=async(value)=>{
          upload('later-file',value,'later.sav');
          await wait(()=>!b('compare').disabled,'review selected save');
          check(!b('later').hidden&&b('editor').hidden,'file report '+message());
          check(fits(),'file report fit');
        };
        check(!b('compare').disabled&&b('later').hidden,'comparison requires click');
        await inspect(bytes);
        check(b('later').innerText.includes('文件与导出副本完全一致')&&all('[data-sc-state="0"]').length===1,'export is not reload evidence');
        q('#sc-back').click();
        const subsequent=bytes.slice(),view=new DataView(subsequent.buffer);
        view.setInt32(other,before===0?1:0,true);
        await inspect(subsequent);
        check(b('later').innerText.includes('文件摘要已变化')&&all('[data-sc-state="0"]').length===1,'unrelated inventory change');
        q('#sc-state').value='4';q('#sc-state').dispatchEvent(new Event('change'));
        check(all('[data-sc-state="4"]').length===1,'unselected item listed');
        q('#sc-back').click();
        view.setInt32(pos,initial,true);
        await inspect(subsequent);
        check(all('[data-sc-state="1"]').length===1&&q('#sc-state').value==='needed','original value');
        q('#sc-back').click();
        view.setInt32(pos,Math.max(initial,qty)<1999999999?Math.max(initial,qty)+1:2,true);
        await inspect(subsequent);
        check(all('[data-sc-state="2"]').length===1,'third value');
        q('#sc-back').click();
        upload('later-file',new Uint8Array(24),'bad.sav');
        await wait(()=>!b('compare').disabled,'invalid file');
        check(b('later').hidden&&message().includes('同一世界文件')&&b('export').disabled,'bad file and retained preview '+message());
      }
      b('undo').click();
      check(b('verify').disabled&&b('export').disabled&&(kind!=='tech'||b('compare').disabled),'no stale hash');
      close();
    }
    check((await read(slotRow)).sha256===source,'original unchanged');
    check(!window.__CTW_ERRORS?.length,'no JS errors');
    Object.assign(result,{source,expected,ok:true,size:bytes.length});
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,250);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();

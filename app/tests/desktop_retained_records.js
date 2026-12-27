// The fixture contains the right number of objects but the wrong survivor.
// An unrelated skill changed too. Only disposable data enters this WebView.
(() => {
  'use strict';
  if(window!==window.top)return;
  const q=s=>document.querySelector(s),all=s=>[...document.querySelectorAll(s)];
  const note=()=>q('#ss-message')?.textContent||q('#sp-status')?.textContent||'';
  const result={ok:false,checks:0};
  const check=(v,msg)=>{if(!v)throw Error(msg+' '+note());result.checks++;};
  const wait=async(f,msg)=>{
    const start=performance.now();
    while(!f()){
      if(performance.now()-start>18500)throw Error(msg+' '+note());
      await new Promise(resolve=>setTimeout(resolve,75));
    }
  };
  async function run(){
    await wait(()=>window.CTWLive&&window.__TAURI__?.core?.invoke,'init');
    const t=window.__retainedTest;
    const data=new Uint8Array(window.__fixtureBytes.length/2);
    for(let n=0;n<data.length;n++)data[n]=parseInt(window.__fixtureBytes.slice(2*n,2*n+2),16);
    delete window.__fixtureBytes;
    window.navigate('saves');
    await wait(()=>q('[data-retained-project]:enabled'),'archive entry');
    q('[data-retained-project]').click();
    await wait(()=>q('#sp-choose:enabled'),'open');
    q('#sp-choose').click();
    await wait(()=>q('#sp-choose:enabled'),'read');
    check(q('#sp-summary').innerText.includes(t.source)&&q('#sp-summary').innerText.includes('手选对象 1 条'),'native source');
    check(!q('#sp-inspect').disabled&&!q('#sp-rehearse').disabled,'archive enabled');
    q('#sp-rehearse').click();
    await wait(()=>q('#sp-choose:enabled'),'rollback');
    check(note().includes('逐字节一致'),'rollback verified');
    q('#sp-inspect').click();
    await wait(()=>q('#sc-back')||q('#sp-choose:enabled'),'direct');
    check(q('#sc-back')&&all('[data-sc-state="0"]').length===1,'exact selected record');
    const has=(el,id)=>new RegExp('#'+id+'(?![0-9])').test(el.innerText);
    const cells=all('[data-sc-state="0"] td');
    check(has(cells[2],t.picked)&&has(cells[2],t.wrong),'original group');
    check(!has(cells[3],t.picked)&&has(cells[3],t.wrong),'correct export');
    q('#sc-back').click();
    const dt=new DataTransfer();
    dt.items.add(new File([data],'later.sav'));
    q('#sp-later-file').files=dt.files;
    q('#sp-later-file').dispatchEvent(new Event('change',{bubbles:true}));
    await wait(()=>q('#sc-back')||q('#sp-choose:enabled'),'later');
    check(q('#sc-back')&&q('#sc-state').value==='needed','manual review required');
    check(all('[data-sc-state="5"]').length===1&&all('[data-sc-state]').length===1,'only suspicious target by default');
    const warning=all('[data-sc-state="5"] td');
    check(!has(warning[3],t.picked)&&has(warning[3],t.wrong),'expected survivor');
    check(has(warning[4],t.picked)&&!has(warning[4],t.wrong)&&warning[5].innerText==='记录有异','actual survivor');
    q('#sc-kind').value='9';q('#sc-kind').dispatchEvent(new Event('change'));
    check(q('#sc-state').value==='4'&&all('[data-sc-state="4"]').length===1,'separate unrelated change');
    const person=q('[data-sc-state="4"]');
    check(has(person,t.person)&&person.innerText.includes(t.skill),'unplanned skill');
    q('#sc-back').click();
    q('.dialog-head [data-action="close-dialog"]').click();
    const invoke=window.__TAURI__.core.invoke;
    const source=t.selected,serials=[t.picked],where={left:t.left,top:t.top};
    const remove=await invoke('rehearse_save_objects',{source,selection:{kind:'picked',serials}});
    const layout=await invoke('rehearse_save_objects',{source,selection:{kind:'copy',serials,...where}});
    check(remove.whole_copy?.ready&&layout.result?.layout_revision,'both proposals');
    const trial=await invoke('create_slot_session',{origin:{kind:'removal',source,serials,revision:remove.whole_copy.revision}});
    const copy=await invoke('create_slot_session',{origin:{kind:'layout',source,selection:{serials,...where},revision:layout.result.layout_revision}});
    const ss=k=>q('#ss-'+k),ready=m=>wait(()=>q('#ss-back:enabled'),m);
    const fits=()=>all('.dialog,.oa-controls,.sp-line,.dialog .btn').every(el=>!el.clientWidth||
       el.scrollWidth<=el.clientWidth+1&&el.scrollHeight<=el.clientHeight+1);
    const pick=async(file,name)=>{
      const picker=ss('file'),transfer=new DataTransfer();
      transfer.items.add(new File([file],name));picker.files=transfer.files;
      picker.dispatchEvent(new Event('change',{bubbles:true}));
      check(!picker.value&&ss('compare').disabled&&ss('next').disabled,'busy and reset');
      await ready('compare');
    };
    const unchanged=async state=>{
      const now=await invoke('open_slot_session',{id:state.id});
      check(now.stamp===state.stamp&&now.step===state.step&&now.sha256===state.sha256,'read-only report');
    };
    q('[data-test-slots]').click();await ready('list');
    check(all('[data-session]').length===2,'two sessions');
    q('[data-session="'+trial.id+'"]').click();await ready('open removal');
    await pick(data,'wrong.txt');
    check(note().includes('.sav')&&!ss('compare').disabled&&!ss('next').disabled,'retry extension');
    const wrongWorld=data.slice();wrongWorld[4]^=1;
    await pick(wrongWorld,'wrong.sav');
    check(note().includes('世界')&&!ss('compare').disabled&&!ss('next').disabled,'retry wrong world');
    await pick(data,'同格另一条.sav');
    check(q('#sc-back')?.textContent==='返回测试槽'&&q('#sc-state')?.value==='needed'&&fits(),'slot comparison');
    check(q('.ss-compare thead')?.textContent.includes('所选文件')&&q('#sc-hint').textContent.includes('未验证游戏重进'),'source and limits');
    check(all('[data-sc-state="5"]').length===1&&has(all('[data-sc-state="5"] td')[4],t.picked),'other record survived');
    q('#sc-kind').value='9';q('#sc-kind').dispatchEvent(new Event('change'));
    check(has(q('[data-sc-state="4"]'),t.person)&&q('[data-sc-state="4"]').innerText.includes(t.skill),'unselected skill in session');
    q('#sc-back').click();
    check(document.activeElement===ss('compare')&&!ss('next').disabled,'back to same step');
    const directory=async()=>{
      ss('directory').click();
      check(ss('compare').disabled&&ss('next').disabled,'block edits while comparing directory');
      await ready('directory');
      check(q('#sd-path')?.textContent.endsWith('observed_slot')&&fits(),'confirm selected directory');
      check(all('[data-comparison]').length===trial.count&&all('[data-comparison="changed"]').length===1&&
        q('[data-world]')?.textContent.includes(trial.file),'one changed world, all companions present');
      check(q('#sd-summary').textContent.includes('整槽存在差异')&&q('#sd-note').textContent.includes('云同步'),'honest directory result');
      q('#sd-detail').click();
      check(q('#sc-back')?.textContent==='返回整槽对照'&&fits(),'nested world detail');
    };
    await directory();
    check(has(q('[data-sc-state="5"]'),t.picked),'directory comparison keeps wrong survivor');
    q('#sc-kind').value='9';q('#sc-kind').dispatchEvent(new Event('change'));
    check(has(q('[data-sc-state="4"]'),t.person),'directory reports unrelated skill');
    q('#sc-back').click();
    check(document.activeElement===q('#sd-detail')&&fits(),'resume directory');
    q('#sc-back').click();
    check(document.activeElement===ss('directory')&&!ss('next').disabled,'resume session after directory');
    await unchanged(trial);
    ss('list').click();await ready('list again');
    q('[data-session="'+copy.id+'"]').click();await ready('open layout');
    ss('next').click();await ready('apply independent layout');
    const applied=await invoke('open_slot_session',{id:copy.id});
    check(applied.step===1&&applied.sha256===copy.copy_sha256&&ss('export').hidden,'layout applied');
    await directory();
    check(q('#oa-totals')?.innerText.includes('未选对象减少 1'),'layout directory inspection');
    q('#sc-back').click();
    check(q('#sd-note')?.textContent.includes('布局不改变槽位文件'),'layout is separate from save files');
    q('#sc-back').click();
    await pick(data,'复制落点核对.sav');
    check(q('#oa-totals')?.innerText.includes('未选对象减少 1')&&fits(),'one fewer unselected record');
    check(q('[data-oa-role="target"]')?.innerText.includes('落点未见')&&q('#oa-note').innerText.includes('图外对象'),'missing destination');
    const origin=all('[data-oa-role="origin"] td');
    check(origin.length===7&&+origin[3].textContent===t.coincident&&+origin[5].textContent===t.coincident-1,'coincident source');
    origin[1].querySelector('summary').click();
    const records=all('[data-oa-role="origin"] details small');
    check(has(records[0],t.picked)&&has(records[1],t.wrong)&&!has(records[2],t.wrong)&&has(records[2],t.picked),'exact serials');
    q('#oa-search').value='#'+t.wrong;q('#oa-search').dispatchEvent(new Event('input'));
    check(all('[data-oa-role]').length===1&&q('[data-oa-role="origin"]'),'find departed serial');
    q('#oa-search').value='';q('#oa-search').dispatchEvent(new Event('input'));
    q('#oa-mode').value='other';q('#oa-mode').dispatchEvent(new Event('change'));
    check(all('[data-oa-role]').length===1&&q('[data-oa-role="origin"]'),'filter other changes');
    q('#oa-mode').value='all';q('#oa-mode').dispatchEvent(new Event('change'));
    const count=all('[data-oa-role]').length;
    check(count===Math.min(t.groups,50)&&q('#oa-next').disabled===(t.groups<=50),'page '+count+'/'+t.groups);
    check(fits(),'full list overflow '+all('.dialog,.oa-controls,.sp-line,.dialog .btn').filter(el=>el.clientWidth&&
      (el.scrollWidth>el.clientWidth+1||el.scrollHeight>el.clientHeight+1)).map(el=>el.className+':'+el.scrollWidth+'/'+el.clientWidth+' '+el.scrollHeight+'/'+el.clientHeight).join());
    if(t.groups>50){q('#oa-next').click();check(!q('#oa-prev').disabled,'page two');}
    result.groups=t.groups;result.coincident=t.coincident;
    q('#sc-back').click();await unchanged(applied);
    ss('undo').click();await ready('undo layout');
    check(ss('next').textContent==='重做一步'&&ss('undo').disabled,'restore layout');
    ss('back').click();
    check(!q('#ss-panel')&&!window.__CTW_ERRORS?.length,'no errors');
    result.checked=t.source;result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,300);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();

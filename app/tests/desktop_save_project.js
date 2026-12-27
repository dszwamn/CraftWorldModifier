// Verify combined plans in production IPC. All exports live in a temporary profile.
(() => {
  'use strict';
  if(window!==window.top) return;
  const q=s=>document.querySelector(s),all=s=>Array.from(document.querySelectorAll(s)),b=k=>q('#sp-'+k);
  const result={ok:false,checks:0};
  const message=()=>b('status')?.textContent||'';
  const check=(v,msg)=>{if(!v) throw Error(msg);result.checks++;};
  const wait=async(fn,msg)=>{
    const start=performance.now();
    while(!fn()){
      if(performance.now()-start>(q('#ss-panel')?32000:15000)) throw Error(msg+' '+message()+' '+(q('#ss-message')?.textContent||''));
      await new Promise(resolve=>setTimeout(resolve,70));
    }
  };
  const set=(node,value,event='change')=>{
    node.value=String(value);
    node.dispatchEvent(new Event(event,{bubbles:true}));
  };
  const close=()=>q('.dialog [data-action="close-dialog"]').click();
  const fits=()=>{const d=q('.dialog');return d.scrollWidth<=d.clientWidth+1 && d.scrollHeight<=d.clientHeight+1;};
  function checkOfflinePages(records,total){
    const pages=Math.max(1,Math.ceil(total/50));
    const pager=q('#offline-pages'),button=action=>pager.querySelector('[data-list-page="'+action+'"]');
    check(records.length===total&&pager?.offsetWidth>0&&pager.textContent.includes('每页 50 项'),'offline total');
    const verify=number=>{
      const start=(number-1)*50,end=Math.min(number*50,total),rows=all('[data-offline-item]');
      const label='offline page '+number;
      check(q('#offline-range').textContent===(total?start+1:0)+'–'+end+' / '+total+' 项'&&
        q('#offline-page-count').textContent==='第 '+number+' / '+pages+' 页'&&rows.length===end-start,label);
      for(const action of ['first','prev','next','last']){
        const boundary=action==='first'||action==='prev'?1:pages;
        check(button(action)?.offsetWidth>0&&button(action).disabled===(number===boundary),label+' '+action);
      }
      check(rows.every((row,i)=>{
        const index=start+i;
        return row.dataset.offlineItem===String(index)&&row.querySelector('[data-offline-select]').dataset.offlineSelect===String(index)&&
          (row.querySelector('small')||row.querySelector('b')).textContent===records[index].id;
      }),label+' source rows');
      return rows.length;
    };
    let seen=verify(1);
    for(let n=2;n<=pages;n++){button('next').click();seen+=verify(n);}
    check(seen===total,'offline complete list');
    if(pages>1){
      button('prev').click();verify(pages-1);
      button('last').click();verify(pages);
      button('first').click();verify(1);
    }
  }
  async function run(){
    await wait(()=>window.CTWLive && window.__TAURI__?.core?.invoke,'init');
    const invoke=window.__TAURI__.core.invoke;
    const catalog=await invoke('get_save_manager_catalog');
    const secondary=window.__CTW_SECONDARY_TEST===true;
    const read=(s,file=secondary?'game2.sav':'game1.sav')=>invoke('get_offline_save_data',{profile:s.profile,slot:s.slot,include_zero:true,file});
    const eligible=r=>secondary?r.state!==2&&!r.id.startsWith('library_'):r.progress>0&&r.progress<1;
    let selected;
    for(const [i,s] of catalog.slots.entries()){
      if(secondary&&!s.files.some(f=>f.name==='game2.sav'))continue;
      const disk=await read(s);
      if(disk.ok && disk.technology?.some(eligible)&&window.__CTW_OBJECT_TEST[disk.sha256]){
        selected={i,s,disk};break;
      }
    }
    check(!!selected,secondary?'need a secondary world':'need a partial research sample');
    const {i,s,disk}=selected;
    const item=disk.entries[0],tech=disk.technology;
    const id=tech.findIndex(eligible);
    result.before=tech[id].state;
    result.file=disk.file;
    const main=await read(s,'game1.sav');
    check(main.ok&&main.file==='game1.sav'&&!main.copy_only,'primary source');
    const source={slot:s.slot,profile:s.profile,sha256:disk.sha256,file:disk.file};
    const inv=await invoke('preview_inventory_copy',{source,changes:[{id:item.id,before:item.quantity,after:item.quantity===0?1:0}]});
    const meta=s.files.find(f=>f.name===disk.file);
    const args={slot:s.slot,profile:s.profile,file:meta.name,modified_ms:meta.modified_ms,size:meta.size};
    const map=await invoke('get_offline_save_map',args);
    const steps=[{layer:'explored',left:0,top:0,right:0,bottom:0,target:1-map.environment.explored[0],filter:'any'}];
    const grid=await invoke('preview_save_map_copy',{source:{...args,sha256:map.sha256},steps});
    check(grid.ok&&inv.ok&&map.sha256===disk.sha256&&grid.project.cells===1,'two side projects');
    window.navigate('saves');
    await window.CTWLive.refresh();
    await wait(()=>q('[data-live-slot="'+i+'"]'),'slots');
    q('[data-live-slot="'+i+'"]').click();
    window.navigate('saves','inventory');
    await wait(()=>q('[data-inv-open="disk"]:enabled'),'disk');
    checkOfflinePages(main.entries,main.chain_length);
    if(secondary){
      const choose=q('#offline-world');
      check(choose&&!choose.hidden&&choose.value==='game1.sav'&&choose.options.length===2,'select world');
      check(disk.copy_only&&disk.header.version===2&&disk.sha256!==main.sha256,'secondary read only');
      q('[data-offline-item]').click();
      set(choose,'game2.sav');
      check(q('[data-inv-open="disk"]').disabled&&!q('[data-offline-item]'),'clear previous table');
      await wait(()=>q('[data-inv-open="disk"]:enabled'),'secondary data');
      check(choose.value===disk.file,'secondary file');
      checkOfflinePages(disk.entries,disk.chain_length);
      check(q('#offline-item-name').textContent.includes('先选择')&&q('#confirm-offline-btn').disabled&&
        q('#confirm-offline-btn').hidden&&q('[data-v2="prepare-offline"]').hidden,'no slot action');
      q('[data-inv-open="disk"]').click();
      await wait(()=>q('[data-ic-row]:enabled'),'load secondary inventory');
      check(q('#ic-source').disabled&&q('#ic-meta').textContent.includes(disk.sha256.slice(0,8))&&
        q('#ic-meta').textContent.includes('game2.sav'),'inventory bound to file');
      q('[data-ic-row]').click();set(q('#ic-mode'),'add');set(q('#ic-qty'),1,'input');
      q('#ic-apply').click();q('#ic-check').click();
      await wait(()=>q('#ic-export:enabled'),'secondary inventory preview');
      q('#ic-export').click();
      await wait(()=>q('#ic-status').innerText.includes('game2.sav'),'secondary inventory export');
      check(fits()&&q('#ic-export').disabled,'inventory copy layout');
      close();
    }
    q('[data-offline-tab="tech"]').click();
    checkOfflinePages(tech,disk.technology_count);
    const open=q('[data-inv-open="disk"]');
    check(open.textContent.includes('整合')&&!open.disabled&&!open.hidden,'button');
    check(!q('#save-project'),'manual');
    open.click();
    await wait(()=>b('target'),'dialog');
    check(all('[data-sp-row]').length===tech.length,'all nodes '+message());
    check(b('apply').disabled&&b('check').disabled&&b('export').disabled,'default guard');
    check(fits(),'initial fit');
    const st=k=>q('#st-'+k);
    const training=await invoke('read_saved_training',{source});
    check(training.ok&&training.file===disk.file&&training.source_sha256===disk.sha256&&training.profiles.length===5,'saved training');
    const direction=training.profiles.find(d=>training.people.some(p=>p.skills.some(v=>d.skills.some(sk=>sk.id===v.id))));
    check(direction&&training.slots.length===8,'available training profile');
    const holds=p=>p.skills.some(v=>direction.skills.some(sk=>sk.id===v.id));
    const trainee=training.people.find(holds);
    const noMatch=training.people.find(p=>!holds(p));
    b('training').click();
    await wait(()=>st('body')&&!st('body').hidden,'training catalog');
    check(fits()&&!q('[data-st-person]:checked')&&st('check').disabled&&st('add').disabled,'training starts unselected');
    set(st('profile'),direction.id);set(st('level'),777,'input');
    set(st('search'),'#'+trainee.serial,'input');
    check(all('[data-st-person]').length===1,'training exact identity');
    st('select').click();
    set(st('search'),'','input');
    if(noMatch)q('[data-st-person="'+noMatch.serial+'"]').click();
    st('gear').click();
    check(fits()&&all('[data-st-slot]').length===8&&!st('slots').hidden,'eight training slots');
    st('check').click();
    await wait(()=>st('add')&&!st('add').disabled||st('note')?.classList.contains('gold'),'verify training');
    check(!st('add').disabled&&st('note').innerText.includes('1 人有变化')&&fits(),st('note').innerText);
    if(noMatch)check(st('note').innerText.includes('1 人无需调整'),'training skip');
    st('add').click();
    check(!b('residents').hidden&&!b('export').disabled&&b('residents').innerText.includes('1 人'),'training merged');
    b('residents').click();
    check(q('.sp-people').innerText.includes('#'+trainee.serial)&&q('.sp-people').innerText.includes('777'),'training target');
    b('people-back').click();
    b('export').click();
    await wait(()=>!b('check').disabled,'training export');
    check(message().includes('save-project.json')&&b('export').disabled,'direct training export '+message());
    b('undo').click();
    check(b('residents').hidden&&b('check').disabled&&b('export').disabled,'training undo');
    b('redo').click();
    check(!b('residents').hidden&&b('export').disabled,'training redo needs review');
    b('undo').click();
    const box=n=>q('[data-sp-row="'+n+'"]');
    b('order').click();
    await wait(()=>b('range'),'view whole tree');
    check(b('range').value==='whole'&&all('[data-so-id]').length===tech.length,'full list');
    check(fits()&&b('warning').innerText.includes('实际解锁条件'),'order layout and disclosure');
    const incomplete=tech.filter(r=>r.state!==2).length;
    check(b('totals').innerText.includes('完成 '+incomplete+' 项'),'expected count');
    set(b('show'),'changes');
    check(all('[data-so-id]').length===incomplete,'changed rows only');
    b('stage').click();
    check(b('changed').innerText.includes(incomplete+' 项')&&!b('undo').disabled,'stage once');
    b('check').click();
    await wait(()=>!b('check').disabled,'preview full tree');
    check(!b('export').disabled&&message().includes('回退通过'),'whole verified '+message());
    b('order').click();await wait(()=>b('range'),'repeat whole tree');
    check(b('stage').disabled,'avoid repeat');
    b('back').click();
    check(!b('export').disabled,'back leaves review intact');
    b('undo').click();
    check(b('check').disabled&&b('changed').innerText.includes('0 项'),'undo whole');
    const ordinary=tech.findLastIndex(r=>!r.id.startsWith('library_')&&r.state!==2);
    check(ordinary>=0,'need an uncompleted non-library record');
    box(ordinary).click();
    b('order').click();
    await wait(()=>b('range'),'column preview');
    check(b('range').value==='columns'&&all('[data-so-id]').some(r=>r.dataset.soId===tech[ordinary].id),'include chosen target');
    check(all('[data-so-id]').every(r=>!r.dataset.soId.startsWith('library_')),'no implicit library completion');
    const span=all('[data-so-id]').length;
    check(span>0&&span<tech.length&&fits(),'narrow scope');
    b('stage').click();
    check(b('export').disabled&&!b('undo').disabled&&!b('check').disabled,'column staged');
    b('undo').click();b('clear').click();
    check(b('check').disabled,'column undo');
    result.treeChanges=incomplete;result.columnNodes=span;
    if(!secondary){
      set(b('filter'),'partial');
      check(!!box(id)&&all('[data-sp-row]').every(n=>tech[Number(n.dataset.spRow)].progress>0),'filter');
    }else check(!!box(id)&&b('editor').innerText.includes('game2.sav'),'secondary technology source');
    box(id).click();
    set(b('target'),'2');
    b('apply').click();
    check(box(id).closest('tr').innerText.includes('100%')&&b('changed').innerText.includes('1 项'),'complete');
    b('undo').click();check(b('check').disabled,'undo');
    b('redo').click();check(!b('check').disabled,'redo');
    set(b('search'),'__hidden__','input');
    check(b('count').textContent.includes('筛选外 1'),'hidden checks');
    set(b('search'),'','input');
    b('check').click();
    await wait(()=>!b('check').disabled,'preview');
    check(!b('export').disabled&&message().includes('回退通过'),'preview '+message());
    const upload=async doc=>{
      const transfer=new DataTransfer();
      transfer.items.add(new File([JSON.stringify(doc)],'project.json',{type:'application/json'}));
      b('file').files=transfer.files;
      b('file').dispatchEvent(new Event('change',{bubbles:true}));
      await wait(()=>!b('import').disabled,'import');
    };
    if(secondary){
      await upload({...inv.project,file:'game1.sav'});
      check(b('export').disabled&&b('inventory').disabled&&message().includes('不一致'),'reject other world');
    }
    await upload({...inv.project,source_sha256:'0'.repeat(64)});
    check(b('export').disabled&&b('inventory').disabled&&message().includes('不一致'),'wrong original');
    await upload(inv.project);
    check(!b('export').disabled&&!b('inventory').disabled&&b('inventory').textContent.includes('1 项'),'inventory '+message());
    await upload(grid.project);
    check(!b('export').disabled&&!b('map').disabled&&b('map').textContent.includes('1 格'),'map '+message());
    const roster=await invoke('read_saved_residents',{source});
    const members=roster.rows.filter(r=>r.skills.length).slice(0,2);
    check(members.length===2&&b('residents').hidden,'two eligible people');
    const projects=[];
    for(const row of members){
      const who={source,serial:row.serial};
      const info=await invoke('read_saved_resident_plan',who);
      const skill=row.skills[0];
      const amount=skill.value===0?4.375:0;
      const plan={skills:[[skill.id,amount]],equipment:[]};
      const draft=await invoke('preview_saved_resident_plan',{...who,stamp:info.stamp,plan});
      check(draft.copy?.verified_rollback,'verified single resident');
      projects.push(draft.copy.document);
      await upload(draft.copy.document);
      check(!b('residents').hidden&&!b('export').disabled&&b('residents').textContent.includes(projects.length+' 人'),'resident added '+message());
    }
    await upload(projects[0]);
    check(b('export').disabled&&message().includes('已经导入'),'refuse duplicate');
    b('residents').click();
    check(fits()&&all('[data-sp-remove-person]').length===2&&q('.sp-people-stock').textContent.includes('库存不变'),'people detail');
    q('[data-sp-remove-person]').click();
    check(b('residents').textContent.includes('1 人')&&b('export').disabled,'remove one');
    b('undo').click();
    check(b('residents').textContent.includes('2 人')&&b('export').disabled,'restore both');
    result.residents=members.map(r=>r.serial);
    const selectedObjects=window.__CTW_OBJECT_TEST[disk.sha256];
    const anchors=new Set(selectedObjects.projection.source.map(v=>JSON.stringify(v))).size;
    check(b('objects').hidden,'default object summary');
    await upload(selectedObjects);
    check(!b('export').disabled&&!b('objects').hidden&&b('objects').textContent.includes(selectedObjects.selected.length+' 项'),'joint selection '+message());
    b('objects').click();
    check(fits()&&all('[data-sp-object]').length===anchors&&b('objects-drop'),'object detail');
    b('objects-drop').click();
    check(b('export').disabled&&b('objects').hidden,'drop object document');
    b('undo').click();
    check(!b('objects').hidden&&b('export').disabled,'undo removal');
    b('redo').click();
    check(b('objects').hidden,'redo removal');
    b('undo').click();
    b('map').click();
    check(b('map').disabled && b('export').disabled,'remove side project');
    b('undo').click();
    check(!b('map').disabled && b('export').disabled,'undo requires preview');
    b('check').click();
    await wait(()=>!b('export').disabled,'combined');
    check(fits(),'combined fit');
    check(!b('keep').checked&&b('apply').offsetTop===b('export').offsetTop,'opt in, one row');
    if(!secondary){
      const ss=k=>q('#ss-'+k),ready=async name=>{
        await wait(()=>ss('back')&&!ss('back').disabled,name);
        check(!ss('message').classList.contains('gold')&&fits(),name+' '+ss('message').textContent);
      };
      const inspect=async (count,state)=>{
        ss('inspect').click();await ready('inspect steps');
        check(q('#sc-back')&&all('[data-sc-state="'+state+'"]').length===count&&all('[data-sc-state]').length===count,
          'checked prefix '+count+' '+q('#sc-totals')?.textContent);
        q('#sc-back').click();
      };
      check(!b('trial').hidden&&!b('trial').disabled,'draft trial entry');
      b('trial').click();await ready('combined draft');
      const digest=()=>q('#ss-table [data-focus] code').title;
      check(ss('count').textContent.includes('第 0 / 4 步')&&digest()===disk.sha256,'4 linked groups');
      await inspect(5+anchors,1);
      ss('next').click();await ready('one step');
      await inspect(1,0);
      ss('apply').click();await ready('remaining changes');
      check(ss('count').textContent.includes('第 4 / 4 步')&&digest()!==disk.sha256,'all groups applied');
      result.trial=digest();
      await inspect(5+anchors,0);
      ss('restore').click();await ready('full rollback');
      check(digest()===disk.sha256&&ss('next').textContent==='重做一步','complete undo');
      ss('back').click();
      check(!q('#ss-panel')&&!b('export').disabled&&!b('keep').checked&&fits(),'keep confirmed draft');
    }
    b('keep').click();
    b('export').click();
    await wait(()=>!b('check').disabled,'export');
    check(message().includes('save-project.json')&&b('export').disabled,'export '+message());
    check(fits()&&message().includes('已保留原档'),'export fit '+message());
    check((await read(s)).sha256===disk.sha256,'source unchanged');
    close();
    check(q('#confirm-offline-btn').disabled,'no pending original save');
    window.navigate('saves');
    await wait(()=>q('[data-retained-project]:enabled'),'retained entry');
    q('[data-retained-project]').click();
    await wait(()=>b('choose'),'retained panel');
    check(b('inspect').disabled&&b('compare').disabled&&!q('#sc-back'),'manual review');
    b('choose').click();
    await wait(()=>!b('choose').disabled,'load retained');
    check(!b('inspect').disabled&&!b('compare').disabled&&fits(),'opened archive '+message());
    check(b('summary').textContent.includes(disk.sha256)&&b('summary').textContent.includes('科技 1 项'),'original digest');
    check(!b('rehearse').disabled&&b('rehearse').offsetTop===b('inspect').offsetTop,'world rollback available');
    b('rehearse').click();
    check(b('choose').disabled&&b('inspect').disabled&&b('compare').disabled,'exclusive rollback rehearsal');
    await wait(()=>!b('choose').disabled,'retained rollback');
    check(message().includes('逐字节一致')&&message().includes(disk.file)&&!b('inspect').disabled&&fits(),'rollback '+message());
    check((await read(s)).sha256===disk.sha256,'rollback kept the source intact');
    check(b('slot-view').hidden&&!b('slot').hidden&&b('slot').offsetTop===b('inspect').offsetTop,'compact slot rehearsal');
    b('slot').click();
    await wait(()=>!b('slot-view').hidden||!b('choose').disabled,'slot selection');
    check(!b('slot-view').hidden&&b('choose').disabled&&fits(),'whole slot preview '+message());
    const wanted=Array.from(b('slot-select').options).find(o=>o.textContent===s.slot+' · '+s.profile);
    check(!!wanted,'explicit profile and slot');
    set(b('slot-select'),wanted.value);
    const sourceFiles=s.files.map(v=>v.name).sort();
    check(!b('slot-run').disabled&&!b('slot-keep').checked,'temporary by default');
    check(JSON.stringify(all('#sp-slot-table tr td:first-child').map(td=>td.textContent).sort())===
      JSON.stringify(sourceFiles),'complete catalog at selected slot');
    check(all('#sp-slot-table [data-target]').length===1&&q('#sp-slot-table [data-target] td').textContent===disk.file,'only the exact file is marked');
    if(secondary)check(q('#sp-slot-table tr:not([data-target]) td').textContent==='game1.sav','retain primary');
    b('slot-keep').click();
    b('slot-run').click();
    check(b('slot-run').disabled&&b('slot-back').disabled&&b('slot-keep').disabled,'exclusive whole slot rehearsal');
    await wait(()=>!b('slot-back').disabled||b('slot-view').hidden,'complete slot');
    check(!b('slot-view').hidden&&b('slot-actions').hidden&&message().includes('两份槽位已保存')&&
      message().includes('逐字节一致')&&fits(),'whole slot receipt '+message());
    result.slot=s.slot;result.slotFiles=sourceFiles;
    b('slot-back').click();
    check(b('slot-view').hidden&&!b('inspect').disabled&&fits(),'return to single project');
    b('inspect').click();
    await wait(()=>q('#sc-back')||!b('choose').disabled,'review saved copy');
    check(!!q('#sc-back')&&fits(),'comparison '+message());
    check(all('[data-sc-state="0"]').length===5+anchors&&all('[data-sc-state]').length===5+anchors,'all changes matched');
    set(q('#sc-kind'),7);
    check(all('[data-sc-state="0"]').length===anchors&&q('#sp-later tbody').textContent.includes('手选')&&fits(),'selected objects');
    set(q('#sc-kind'),9);
    check(all('[data-sc-state="0"]').length===2&&result.residents.every(n=>q('#sp-later tbody').textContent.includes('#'+n))&&fits(),'exact residents');
    if(q('#sc-kind option[value="rooms"]')){
      set(q('#sc-kind'),'rooms');
      check(q('#sc-state').hidden&&q('#sc-hint').textContent.includes('未确认归属'),'room review scope');
      check(!q('.sd-room[open]')&&fits(),'closed outlines');
      if(q('.sd-room')){
        q('.sd-room summary').click();
        check(q('.sd-room[open]').textContent.includes('固定对象')&&fits(),'room details');
      }
    }else check(q('#sc-hint').textContent.includes('结构未核对'),'review unsupported');
    set(q('#sc-kind'),5);
    check(q('#sc-state').hidden&&all('.sp-direct th').length===5,'restore direct table');
    check(all('[data-sc-state="0"]').length===1&&q('#sp-later tbody').textContent.includes('100%'),'exact technology');
    q('#sc-back').click();
    check(!b('editor').hidden&&!b('inspect').disabled&&b('later').hidden,'review back');
    close();
    check((await read(s)).sha256===disk.sha256,'no writes on reopen');
    check((await read(s,'game1.sav')).sha256===main.sha256,'no change to primary');
    check(!window.__CTW_ERRORS?.length,'no errors');
    result.source=disk.sha256;
    result.tech=tech.length;result.id=tech[id].id;result.progress=tech[id].progress;
    result.ok=true;
  }
  document.addEventListener('DOMContentLoaded',()=>run().catch(e=>{result.error=String(e?.message||e).slice(0,250);})
    .finally(()=>{document.title='CTW_TEST_RESULT:'+JSON.stringify(result);}),{once:true});
})();

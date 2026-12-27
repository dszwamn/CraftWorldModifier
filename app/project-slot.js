// Whole-slot rehearsals are opt-in. No source reading on initial opening,
// no editing of a slot, no path supplied for the output or individual files.
(() => {
  'use strict';
  const hash=s=>typeof s==='string'&&/^[a-f0-9]{64}$/.test(s);
  const text=s=>typeof s==='string'&&!!s;
  const map=/^game\d+\.sav$/i;
  const size=n=>Number.isSafeInteger(n)&&n>=0&&n<=64*1024*1024;
  const item=v=>v&&text(v.name)&&/^(?:game\d+\.sav|info)(?:\.bak)?$/i.test(v.name)&&
    hash(v.sha256)&&size(v.size)&&(!map.test(v.name)||v.size>=8);
  const equal=(a,b)=>a?.name===b?.name&&a?.sha256===b?.sha256&&a?.size===b?.size;
  const valid=(data,pending)=>{
    const p=pending.project;
    if(!data||data.loaded_in_game!==false||data.rehearsal_only!==true||!hash(data.sha256)||
       !text(data.slot)||!/^slot\d+$/i.test(data.slot)||!Array.isArray(data.files)||data.files.length>512||
       !item(data.applied)||data.applied.name!==p.file||data.applied.sha256!==p.copy_sha256||
       data.applied.size!==pending.bytes+(p.length_delta??0))return false;
    const seen=new Set();
    let total=data.applied.size,found=false;
    for(const file of data.files){
      if(!item(file))return false;
      const key=file.name.toLowerCase();
      if(seen.has(key)||key==='info'&&!file.size)return false;
      seen.add(key);
      if(file.name===p.file){
        if(file.size!==pending.bytes||file.sha256!==p.source_sha256)return false;
        found=true;total+=file.size;
      }else total+=file.size*2;
    }
    return found&&seen.has('game1.sav')&&seen.has('info')&&total<=256*1024*1024;
  };

  function checked(r,slot,pending,retain=false){
    const next=r?.whole_slot;
    return r?.ok===true&&r.read_only===true&&r.loaded_in_game===false&&r.rehearsal_only===true&&
      r.revision===pending.revision&&r.file===pending.project.file&&
      (retain?text(r.path):r.path===undefined)&&valid(next,pending)&&next.sha256===slot.sha256&&
      next.slot===slot.slot&&next.files.length===slot.files.length&&r.unchanged===slot.files.length-1&&
      next.files.every((f,i)=>equal(f,slot.files[i]))&&equal(next.applied,slot.applied)&&
      equal(r.applied,slot.applied)&&equal(r.returned,slot.files.find(v=>v.name===r.file));
  }

  function choices(r,pending){
    if(!r?.ok||r.read_only!==true||r.revision!==pending.revision||r.file!==pending.project.file||
       !Number.isSafeInteger(r.skipped)||r.skipped<0||!Array.isArray(r.choices))return false;
    const profiles=new Set(),stamps=new Set();
    for(const option of r.choices){
      if(!text(option?.profile)||!hash(option.stamp)||!valid(option.whole_slot,pending))return false;
      const key=JSON.stringify([option.profile,option.whole_slot.slot]);
      if(profiles.has(key)||stamps.has(option.stamp))return false;
      profiles.add(key);stamps.add(option.stamp);
    }
    return true;
  }

  function mount({el,get,invoke,escape,integer,note,current,working,lock,sessions}){
    const panel=el('slot-view'),entry=el('slot'),back=el('slot-back'),world=el('slot-select');
    const table=el('slot-table'),save=el('slot-keep'),run=el('slot-run');
    let items=[],selected=null,savedNote='',warned=false;
    const matches=p=>current()&&p&&get()===p;
    const reset=()=>{
      items=[];selected=null;world.replaceChildren();table.replaceChildren();
      panel.hidden=true;el('default-view').hidden=false;save.checked=false;
      entry.textContent='整槽演练…';
      el('rehearse').textContent='演练单档回退';
      entry.title='按原档内容查找可用于演练的完整槽位。不会替换游戏里的存档。';
    };
    const close=()=>{
      if(working()||!current())return;
      panel.hidden=true;el('default-view').hidden=false;
      items=[];selected=null;save.checked=false;world.replaceChildren();table.replaceChildren();
      lock(false);note(savedNote,warned);
      entry.focus();
    };
    function render(data){
      const p=get().project;
      table.replaceChildren();
      if(!data)return;
      const fragment=document.createDocumentFragment();
      const file=e=>`<code title="${e.sha256}">${e.sha256.slice(0,12)}…</code>`;
      for(const f of data.files){
        const target=f.name===p.file;
        const row=document.createElement('tr');
        const delta=data.applied.size-f.size;
        row.innerHTML=`<td>${escape(f.name)}</td><td>${integer(f.size)}</td><td>${file(f)}</td>
          <td>${target?file(data.applied):'与原档相同'}</td>
          <td>${target?'方案'+(delta?' '+(delta>0?'+':'−')+integer(Math.abs(delta))+' B':' · 等长'):'保留'}</td>`;
        if(target)row.dataset.target='true';
        fragment.appendChild(row);
      }
      table.appendChild(fragment);
    }
    function ready(){
      const block=working()||!current();
      back.disabled=block;
      el('slot-trial').disabled=block||!get()?.whole_slot&&!selected;
      world.disabled=block||items.length<2;
      run.disabled=save.disabled=block||!selected||!!get()?.whole_slot;
    }
    const choose=()=>{
      if(working())return;
      save.checked=false;
      selected=items.find(v=>v.stamp===world.value)||null;
      render(selected?.whole_slot);
      world.title=selected?.profile||'';
      ready();
      note(selected?'本次只替换临时槽位中的 '+get().project.file+'，其余 '+(selected.whole_slot.files.length-1)+' 份文件逐字节核对。':
        '有多个槽位与保留原档吻合，请按来源选择。');
    };
    world.onchange=choose;
    el('slot-trial').onclick=()=>{
      const pending=get();
      if(!matches(pending)||working()||panel.hidden||el('slot-trial').disabled)return;
      const revision=pending.revision;
      if(pending.whole_slot)return sessions({kind:'whole',revision},pending.whole_slot);
      if(selected&&selected.stamp===world.value){
        sessions({kind:'retained',revision,profile:selected.profile,slot:selected.whole_slot.slot,
          stamp:selected.stamp},selected.whole_slot);
      }
    };
    back.onclick=close;
    entry.onclick=async()=>{
      const pending=get();
      if(!matches(pending)||working()||!panel.hidden)return;
      savedNote=el('status').textContent;warned=el('status').classList.contains('gold');
      items=[];selected=null;save.checked=false;
      const kept=pending.whole_slot;
      el('slot-head').textContent=kept?'已保存的槽位 · '+kept.slot:'整槽演练 · '+pending.project.file;
      el('slot-options').hidden=el('slot-actions').hidden=!!kept;
      if(kept){
        render(kept);panel.hidden=false;el('default-view').hidden=true;lock(false);
        note('两份完整槽位均已核对，未再次访问游戏槽位。');
        ready();return;
      }
      lock(true);note('正在查找与原档逐字节相同的世界文件并核对同槽位文件…');
      try{
        const response=await invoke('preview_project_slots',{revision:pending.revision});
        if(!matches(pending))return;
        if(!choices(response,pending))throw Error(response?.error||'整槽清单与方案不一致，请重新核对。');
        items=response.choices;
        if(!items.length){
          note(response.skipped?'找到内容相同的世界，但同槽位文件不完整、包含其他文件或仍在变化。可单独演练世界回退。':
            '没有找到与保留原档完全相同的世界。槽位可能已轮换，仍可单独演练世界回退。',true);
          return;
        }
        const options=items.map(v=>new Option(v.whole_slot.slot+' · '+v.profile,v.stamp));
        if(items.length>1)options.unshift(new Option('请选择来源（'+items.length+' 个匹配槽位）',''));
        world.replaceChildren(...options);
        panel.hidden=false;el('default-view').hidden=true;
      }catch(e){if(matches(pending))note(String(e?.message||e),true);}
      finally{
        if(matches(pending)){
          lock(false);
          if(!panel.hidden)choose();
        }
      }
    };
    run.onclick=async()=>{
      const pending=get(),pick=selected,retain=save.checked;
      if(!matches(pending)||working()||panel.hidden||!pick||pick.stamp!==world.value||pending.whole_slot)return;
      lock(true);ready();note('正在临时槽位应用方案，核对所有文件并回退…');
      try{
        const r=await invoke('rehearse_project_slot',{revision:pending.revision,profile:pick.profile,
          slot:pick.whole_slot.slot,stamp:pick.stamp,retain});
        if(!matches(pending))return;
        if(!checked(r,pick.whole_slot,pending,retain))throw Error(r?.error||'整槽演练结果与预览不一致。');
        savedNote='已核对 '+r.whole_slot.files.length+' 份文件。仅 '+r.file+' 按方案变化，回退后全部逐字节一致。未验证游戏载入。'+
          (retain?'两份槽位已保存到 '+r.path:'未保留临时文件。');
        warned=false;note(savedNote);
        if(retain){selected=null;world.replaceChildren();el('slot-options').hidden=el('slot-actions').hidden=true;}
      }catch(e){
        if(matches(pending)){
          selected=null;items=[];world.replaceChildren();table.replaceChildren();save.checked=false;
          el('default-view').hidden=false;panel.hidden=true;
          note(String(e?.message||e)+' 请重新打开整槽演练。',true);
        }
      }finally{if(matches(pending)){lock(false);ready();}}
    };
    reset();
    return {reset,renderHeader(pending){
      if(pending.whole_slot){
        entry.textContent='整槽文件…';
        entry.title='查看已保存的两份槽位中的文件与摘要。';
      }
    }};
  }

  window.CTWProjectSlot=Object.freeze({valid,checked,mount});
})();

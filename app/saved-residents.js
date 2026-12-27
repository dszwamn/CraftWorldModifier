// The roster belongs to the exact bytes already shown in the offline tab.
// Nothing here associates its residents with the running game.
(() => {
  'use strict';
  const valid=v=>typeof v==='string' && /^[a-f0-9]{64}$/.test(v);
  const item=i=>typeof i?.id==='string'&&typeof i?.title==='string';
  function check(r,source){
    if(!r?.ok)throw Error(r?.error||'未读取到存档居民。');
    if(!r.read_only || r.file!==source.file || r.source_sha256!==source.sha256 ||
       !Array.isArray(r.rows) || new Set(r.rows.map(v=>v.serial)).size!==r.rows.length ||
       new Set(r.rows.map(v=>v.name_key)).size!==r.rows.length ||
       !r.rows.every(v=>Number.isInteger(v.serial)&&v.serial>0&&valid(v.name_key)&&typeof v.name==='string'&&v.name&&
         ['男','女'].includes(v.gender)&&Number.isInteger(v.col)&&Number.isInteger(v.row)&&
         Array.isArray(v.skills)&&v.skills.every(i=>item(i)&&i.id&&Number.isFinite(i.value))&&
         Array.isArray(v.equipment)&&v.equipment.length===8&&v.equipment.every(i=>item(i)&&i.key&&i.label)&&
         new Set(v.equipment.map(i=>i.key)).size===8&&Array.isArray(v.carried)&&v.carried.every(i=>item(i)&&i.id)&&
         (v.capacity===undefined||window.CTWPack.validEstimate(v.capacity)&&v.capacity.carried===v.carried.length))) {
      throw Error('存档居民或来源信息不完整，请刷新所选世界。');
    }
    return r.rows;
  }
  async function compare({source,rows,invoke,dialog,escape,isCurrent,back,use}){
    dialog('居民与备份对照',`<section id="resident-delta">
      <div class="rd-row"><span id="rd-total" role="status">正在复核所选存档和相邻备份…</span>
        <button id="rd-back" class="btn">返回名单</button></div>
      <div class="rd-row"><input id="rd-search" type="search" placeholder="姓名、#序号、技能或物品" aria-label="筛选居民差异" disabled>
        <select id="rd-kind" aria-label="差异类型" disabled><option value="">全部差异</option><option value="identity">名单变化</option>
          <option value="skill">个人技能</option><option value="equipment">装备</option><option value="carried">随身物品</option></select>
        <span id="rd-page" class="help"></span><button class="btn" id="rd-prev" disabled>上一页</button><button class="btn" id="rd-next" disabled>下一页</button></div>
      <div id="rd-list"></div>
      <div class="rd-row"><span id="rd-note" role="status"></span><button class="btn" id="rd-clear" disabled>清除选择</button>
        <button class="btn soft" id="rd-use" disabled>带入个人方案</button></div>
      <div class="help">备份可能来自不同时间或不同世界。请先核对人物，勾选同一人的技能或装备后，才会按备份值生成方案。</div>
    </section>`);
    const host=document.getElementById('resident-delta'),el=k=>host.querySelector('#rd-'+k),active=()=>host.isConnected&&isCurrent();
    el('back').onclick=()=>{if(isCurrent())back();};
    try{
      const r=await invoke('compare_saved_residents',{source});
      if(!active())return;
      const d=r?.residents,delta=window.CTWRosterDelta;
      if(!r?.ok)throw Error(r?.error||'备份不可读。');
      if(r.read_only!==true||r.live!==false||r.file!==source.file||r.source_sha256!==source.sha256||
        !valid(r.backup_sha256)||r.same_world_confirmed!==false||!d?.ok||!delta.valid(d)||d.after!==rows.length)
        throw Error('备份或当前居民表与所选存档不符。');
      const roster=new Map(rows.map(person=>[person.serial,person]));
      const entries=d.changes.map((row,i)=>{
        const person=roster.get(row.serial);
        if(row.kind==='identity'?(row.after?person?.name!==row.after.name:!!person):person?.name!==row.name)
          throw Error('差异与该居民的当前身份不符。');
        const values=delta.values(row,'备份','当前');
        return {row,i,values,search:[...values,row.key].join(' ').toLowerCase(),allowed:['skill','equipment'].includes(row.kind)};
      });
      el('total').textContent=source.file+' · 备份 '+d.before+' 人 → 当前 '+d.after+' 人 · 仅备份 '+d.old_only+' · 仅当前 '+d.new_only+' · 同号资料不同 '+d.conflicts;
      el('total').title=source.file+'.bak · '+r.backup_sha256;
      const chosen=new Set(),size=60;
      let page=0,busy=false;
      const selected=()=>roster.get(entries[chosen.values().next().value]?.row.serial);
      function paint(){
        const query=el('search').value.trim().toLowerCase(),kind=el('kind').value;
        const filtered=entries.filter(v=>(!kind||v.row.kind===kind)&&
          (/^#\d+$/.test(query)?'#'+v.row.serial===query:v.search.includes(query)));
        const person=selected(),list=el('list'),offset=page*size;
        el('page').textContent=filtered.length+' 项 · '+(page+1)+' / '+Math.max(1,Math.ceil(filtered.length/size));
        el('prev').disabled=busy||!page;el('next').disabled=busy||filtered.length<=offset+size;
        el('search').disabled=el('kind').disabled=busy;
        el('clear').disabled=el('use').disabled=busy||!chosen.size;
        el('note').textContent=person?person.name+' · #'+person.serial+' 已选 '+chosen.size+' 项（含筛选外）':'选择一名居民的差异。名单及随身物品仅供对照。';
        list.innerHTML=filtered.length?`<table><thead><tr><th>选</th><th>居民</th><th>项目</th><th>相邻备份</th><th>当前存档</th></tr></thead><tbody>`+
          filtered.slice(offset,offset+size).map(({row,i,values,allowed})=>`<tr><td>${allowed?
            `<input type="checkbox" data-rd-pick="${i}" aria-label="${escape(values[0]+' '+values[1])}" ${chosen.has(i)?'checked':''} ${busy||person&&person.serial!==row.serial?'disabled':''}>`:'—'}
            </td>${values.map(v=>'<td>'+escape(v)+'</td>').join('')}</tr>`).join('')+'</tbody></table>':
          '<div class="empty-state">'+(entries.length?'没有匹配的差异':'两份名单、技能、装备和随身物品均相同')+'</div>';
      }
      const reset=()=>{page=0;paint();el('list').scrollTop=0;};
      el('search').oninput=el('kind').onchange=reset;
      el('prev').onclick=()=>{page--;paint();el('list').scrollTop=0;};
      el('next').onclick=()=>{page++;paint();el('list').scrollTop=0;};
      el('clear').onclick=()=>{chosen.clear();paint();};
      el('list').onchange=e=>{
        const input=e.target.closest('[data-rd-pick]');
        if(!input||busy||input.disabled)return;
        const i=Number(input.dataset.rdPick);
        if(input.checked)chosen.add(i);else chosen.delete(i);
        const scroll=el('list').scrollTop;
        paint();el('list').scrollTop=scroll;
        el('list').querySelector('[data-rd-pick="'+i+'"]')?.focus({preventScroll:true});
      };
      el('use').onclick=async()=>{
        const person=selected();
        if(busy||!person||!active())return;
        const indices=[...chosen].sort((a,b)=>a-b);
        busy=true;paint();el('note').textContent='正在重新核对两份文件…';
        try{
          const draft=await invoke('draft_saved_resident_fields',{source,backup_sha256:r.backup_sha256,serial:person.serial,indices});
          if(!active())return;
          if(!draft?.ok)throw Error(draft?.error||'未生成个人方案。');
          if(draft.live!==false||draft.read_only!==true||draft.file!==source.file||draft.source_sha256!==source.sha256||
            draft.backup_sha256!==r.backup_sha256||draft.serial!==person.serial||draft.name_key!==person.name_key||
            JSON.stringify(indices)!==JSON.stringify(draft.indices)||typeof draft.document!=='string')throw Error('方案与勾选的差异不符。');
          const proposed=JSON.parse(draft.document).changes;
          const fields=indices.map(i=>entries[i].row);
          const expected=k=>fields.filter(row=>row.kind===k).map(row=>[row.key,k==='skill'?row.before:row.before?.id.toLowerCase()??null]);
          if(JSON.stringify(proposed?.skills)!==JSON.stringify(expected('skill'))||
            JSON.stringify(proposed?.equipment)!==JSON.stringify(expected('equipment')))throw Error('方案中的数值与备份不符。');
          use(person,draft.document);
        }catch(e){if(active()){busy=false;paint();el('note').textContent=String(e?.message||e);}}
      };
      paint();
    }catch(e){if(active())el('total').textContent=String(e?.message||e);}
  }
  window.CTWSavedResidents=({source,label,invoke,dialog,escape,isCurrent,transfer=null,openHealth})=>{
    let query='',picked=null;
    async function open(verifiedRows=null){
      if(!isCurrent())return;
      dialog('存档居民',`<section id="saved-residents">
        <div class="srd-toolbar"><label class="searchbox"><input type="search" id="srd-search" aria-label="搜索居民" placeholder="姓名、技能、装备或携带物品" disabled></label>
        <span id="srd-count" class="help"></span><span class="help" id="srd-world" title="${escape(source.sha256)}">${escape(label)} · ${escape(source.file)}</span></div>
        <div class="srd-content"><div id="srd-list" aria-label="存档居民名单"></div><div id="srd-details"></div></div>
        <div class="srd-toolbar"><span id="srd-status" role="status" class="help">正在读取所选存档…</span>
        <button class="btn" id="srd-history" disabled>对照备份</button>
        <button class="btn" id="srd-world-records" disabled>宠物与魔法门…</button>
        <button class="btn soft" id="srd-plan" disabled>个人方案</button></div>
      </section>`);
      const host=document.getElementById('saved-residents'),el=k=>host.querySelector('#srd-'+k);
      const active=()=>host.isConnected&&isCurrent();
      const details=el('details'),list=el('list'),field=el('search');
      const hint=transfer?'待带入 '+transfer.count+' 项目标。请手动选人，按该存档重新核对。':'只显示保存时的记录。序号仅在本文件内用于区分同名居民。';
      if(transfer){
        el('history').textContent='重选存档';el('history').disabled=false;
        el('history').onclick=()=>{if(active())transfer.choose();};
        el('world-records').hidden=true;el('plan').textContent='带入并核对';
      }
      let rows=[];
      function detail(){
        el('plan').disabled=!picked||!window.CTWResidentPlan;
        if(!picked){
          details.innerHTML=`<div class="empty-state">${rows.length?'选择一名居民查看个人记录':'这份存档没有居民'}</div>`;
          return;
        }
        const r=picked;
        const chip=i=>`<span class="srd-chip" title="${escape(i.id)}">${escape(i.title||i.id)}</span>`;
        const worn=r.equipment.filter(i=>i.id).length;
        const c=r.capacity,summary=c?' · 预计容量 '+(c.total===null?'待核对':c.total+'（基础 '+c.base+' + 装备 '+c.bonus+'）'):'';
        const carried=new Map();
        for(const i of r.carried){
          if(!carried.has(i.id))carried.set(i.id,{...i,count:0});
          carried.get(i.id).count++;
        }
        details.innerHTML=`<header><b>${escape(r.name)}</b><span>${r.gender} · #${r.serial}</span><span class="mono">格 (${r.col}, ${r.row})</span></header>
          <h4>个人技能 · ${r.skills.length}</h4><div class="srd-chips">${r.skills.map(i=>`<span class="srd-chip" title="${escape(i.id)}">${escape(i.title)} <b>${Number(i.value.toFixed(4))}</b></span>`).join('')||'<span class="help">没有个人技能</span>'}</div>
          <h4>装备 · ${worn} / 8</h4><div class="srd-gear">${r.equipment.map(i=>`<div title="${escape(i.id)}"><span class="help">${escape(i.label)}</span><strong class="${i.id?'':'help'}">${escape(i.title||i.id||'空槽')}</strong></div>`).join('')}</div>
          <h4>随身物品 · ${r.carried.length} 件${summary}</h4><div class="srd-chips">${[...carried.values()].map(i=>chip({...i,title:(i.title||i.id)+' × '+i.count})).join('')||'<span class="help">没有携带物品</span>'}</div>`;
      }
      function paint(){
        const q=query.trim().toLowerCase();
        const filtered=rows.filter(r=>q.startsWith('#')?q==='#'+r.serial:
          [r.name,r.gender,'#'+r.serial,...[...r.skills,...r.equipment,...r.carried].flatMap(i=>[i.title,i.id])].some(t=>t.toLowerCase().includes(q)));
        if(!filtered.includes(picked))picked=null;
        el('count').textContent=filtered.length+' / '+rows.length+' 人';
        list.innerHTML=filtered.map(r=>`<button data-srd-pick="${r.serial}" aria-pressed="${r===picked}">
            <span><b>${escape(r.name)}</b><small>${r.gender} · #${r.serial}</small></span>
            <small>${r.skills.length} 技能 · ${r.carried.length} 件随身物品</small></button>`).join('')
            ||`<div class="empty-state">${rows.length?'没有匹配的居民':'名单为空'}</div>`;
        detail();
      }
      try{
        // 从宠物页返回时沿用本次打开、同一来源已核对的名单，不排在未完成的读取后面。
        if(verifiedRows)rows=verifiedRows;
        else{
          const r=await invoke('read_saved_residents',{source});
          if(!active())throw Error('已切换存档，请重新打开。');
          rows=check(r,source);
        }
        picked=rows.find(v=>v.name_key===picked?.name_key)||null;
        field.value=query;field.disabled=false;
        el('history').disabled=false;
        if(!transfer)el('history').onclick=()=>{
          if(!active())return;
          compare({source,rows,invoke,dialog,escape,isCurrent,back:open,use:(person,draft)=>{
            picked=person;query='#'+person.serial;
            window.CTWResidentPlan({name_key:person.name_key,name:person.name+' · #'+person.serial,
              pid:null,invoke,escape,dialog,isCurrent,disk:{source,serial:person.serial,draft,back:open}});
          }});
        };
        el('world-records').disabled=!!transfer;
        el('world-records').onclick=()=>{
          if(active())window.CTWSavedInhabitants({source,label,invoke,dialog,escape,isCurrent,back:()=>open(rows),openHealth});
        };
        el('status').textContent=hint;
        paint();
        list.querySelector('[aria-pressed=true]')?.scrollIntoView({block:'nearest'});
        field.oninput=()=>{query=field.value;paint();};
        list.onclick=e=>{
          const b=e.target.closest('[data-srd-pick]');
          if(!b||!active())return;
          picked=rows.find(v=>v.serial===Number(b.dataset.srdPick))||null;
          for(const btn of list.querySelectorAll('button'))btn.setAttribute('aria-pressed',String(btn===b));
          details.scrollTop=0;detail();
        };
        el('plan').onclick=()=>{
          if(!active()||!picked)return;
          window.CTWResidentPlan({name_key:picked.name_key,name:picked.name+' · #'+picked.serial,
            pid:null,invoke,escape,dialog,isCurrent,disk:{source,serial:picked.serial,back:open,draft:transfer?.draft}});
        };
      }catch(error){
        if(!host.isConnected)return;
        el('status').textContent=String(error?.message||error);
        details.textContent='无法复核居民表，请关闭后刷新存档。';
        el('plan').disabled=true;
      }
    }
    open();
  };
})();

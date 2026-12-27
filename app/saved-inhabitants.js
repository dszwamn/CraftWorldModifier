// Resolve reciprocal links within one file. Never infer ownership across saves.
(() => {
  'use strict';
  const kinds=[
    ['pets','宠物',{basilisk_pet:'青蛙人',catowl_pet:'猫头鹰宠物',crip_catowl_pet:'骷髅猫头鹰宠物',imp_pet:'小鬼宠物'}],
    ['houses','宠物屋',{basilisk_pet_house:'青蛙人宠物屋',cat_pet_house:'猫头鹰宠物屋',crip_cat_pet_house:'骷髅猫头鹰宠物屋',imp_pet_house:'小鬼宠物屋',primal_pet_house:'原始宠物屋'}],
    ['doors','魔法门',{mportal:'普通限时门',mportal_s:'特殊魔法门'}]
  ];
  // 兼容旧版存档页和物品表中的名称，展示与关联仍按同一标识处理。
  const aliases={imp_pet:['小恶魔宠物'],imp_pet_house:['小恶魔宠物屋','小鬼的房子']};
  const int=Number.isSafeInteger, count=(v,n)=>int(v)&&v>=0&&v<=n;
  const hash=v=>typeof v==='string'&&/^[0-9a-f]{64}$/.test(v);
  const species={imp_pet_house:'imp_pet',basilisk_pet_house:'basilisk_pet',primal_pet_house:'basilisk_pet',
    cat_pet_house:'catowl_pet',crip_cat_pet_house:'crip_catowl_pet'};
  function links(data){
    const pairs={pets:new Map(),houses:new Map(),doors:new Map()};
    if(!data||data.links===undefined)return pairs;
    if(!Array.isArray(data.links)||data.links.length>Math.min(data.pets.length,data.houses.length))throw Error('宠物关联数量不一致。');
    const pets=new Map(data.pets.map(r=>[r.serial,r.id])),houses=new Map(data.houses.map(r=>[r.serial,r.id]));
    for(const pair of data.links){
      if(!pair||!pets.has(pair.pet)||!houses.has(pair.house)||pairs.pets.has(pair.pet)||pairs.houses.has(pair.house)||
         pets.get(pair.pet)!==species[houses.get(pair.house)])throw Error('宠物和宠物屋的记录不一致。');
      pairs.pets.set(pair.pet,pair.house);pairs.houses.set(pair.house,pair.pet);
    }
    return pairs;
  }
  function valid(r){
    if(!r||![r.width,r.height].every(n=>count(n,1000)&&n)||r.width*r.height>200000||
      !count(r.creatures,100000)||!r.creatures||!count(r.objects,20000)||
      !kinds.every(([key])=>Array.isArray(r[key]))||r.pets.length>r.creatures||
      r.houses.length+r.doors.length>r.objects)return false;
    const ids=[new Set(),new Set()];
    for(const [k,,names] of kinds){
      const seen=ids[Number(k!=='pets')];
      for(const v of r[k]){
        if(typeof v?.id!=='string'||!Object.hasOwn(names,v.id)||!count(v.serial,0xfffffffe)||!v.serial||seen.has(v.serial)||
          !int(v.col)||!int(v.row)||Math.abs(v.col)>1e6||Math.abs(v.row)>1e6||
          v.on_map!==(count(v.col,r.width-1)&&count(v.row,r.height-1))||!v.on_map&&k!=='pets')return false;
        seen.add(v.serial);
      }
    }
    return true;
  }
  function compare(result,source){
    const now=result?.data,bak=result?.backup;
    if(result?.ok!==true||result.read_only!==true||result.live!==false||result.same_world_confirmed!==false||
      !hash(source.sha256)||result.file!==source.file||result.source_sha256!==source.sha256||!valid(now))
      throw Error(result?.error||'存档记录或来源不一致，请重新选择世界。');
    const old=bak?.ok===true?bak.data:null;
    if(old?!hash(bak.sha256)||!valid(old)||old.width!==now.width||old.height!==now.height:
      bak?.ok!==false||typeof bak.error!=='string'||!bak.error)throw Error('备份记录或地图尺寸不一致。');
    if(old&&bak.sha256===source.sha256&&(old.creatures!==now.creatures||old.objects!==now.objects))
      throw Error('相同摘要对应的文件记录不一致。');
    const groups=new Map(),current=links(now),previous=links(old);
    for(const [data,side] of [[now,'current'],[old,'previous']]){
      if(!data)continue;
      for(const [kind,label,names] of kinds){
        for(const v of data[kind]){
          const key=v.id+'@'+v.col+','+v.row;
          if(!groups.has(key))groups.set(key,{kind,label,name:names[v.id],id:v.id,col:v.col,row:v.row,
            on:v.on_map,current:[],previous:[]});
          groups.get(key)[side].push(v.serial);
        }
      }
    }
    for(const g of groups.values()){
      g.previous.sort((a,b)=>a-b);g.current.sort((a,b)=>a-b);
      const sameIds=g.current.join(',')===g.previous.join(',');
      g.same=!!old&&sameIds&&g.current.every(n=>current[g.kind].get(n)===previous[g.kind].get(n));
      g.note=!old?'未对照':g.same?'记录一致':!g.previous.length?'仅所选存档':!g.current.length?'仅备份':
        sameIds?'关联不同':g.current.length===g.previous.length?'序号不同':'数量不同';
      if(bak.sha256===source.sha256&&!g.same)throw Error('相同摘要对应的文件记录不一致。');
    }
    return {old,now,current,previous,groups:[...groups.values()]};
  }
  window.CTWSavedInhabitants=async({source,label,invoke,dialog,escape,isCurrent,back,openHealth})=>{
    dialog('宠物与魔法门',`<section id="saved-inhabitants">
      <div class="si-line"><strong id="si-world" title="${escape(source.sha256)}">${escape(label)} · ${escape(source.file)}</strong>
        <button class="btn soft" id="si-health" hidden>宠物与生物副本…</button>
        <button class="btn" id="si-back">返回居民</button></div>
      <div id="si-body" hidden>
        <div id="si-totals"></div>
        <div class="si-line"><select id="si-kind" aria-label="记录类别"><option value="">全部类别</option>
          ${kinds.map(([id,s])=>`<option value="${id}">${s}</option>`).join('')}</select>
          <input type="search" id="si-find" aria-label="搜索记录" placeholder="名称、标识、#序号或坐标 x,y">
          <label><input id="si-only" type="checkbox"> 只看差异</label>
          <span id="si-nav"></span><button class="btn" id="si-prev">上一页</button><button class="btn" id="si-next">下一页</button>
        </div>
        <div class="si-grid"><table class="v2-table"><thead><tr><th>名称</th><th>格坐标</th><th>所选存档</th><th>同名备份</th><th>对照结果</th></tr></thead>
          <tbody></tbody></table></div>
      </div>
      <div class="help" id="si-hint" role="status">正在核对存档中的生物表和对象表…</div></section>`);
    const host=document.getElementById('saved-inhabitants'),el=id=>host.querySelector('#si-'+id);
    const active=()=>host.isConnected&&isCurrent();
    el('back').onclick=()=>{if(active())back();};
    try{
      const result=await invoke('read_saved_inhabitants',{source});
      if(!active()){
        if(host.isConnected)el('hint').textContent='所选存档已切换，请重新打开。';
        return;
      }
      const {now,old,groups,current,previous}=compare(result,source);
      if(openHealth){
        el('health').hidden=false;
        el('health').onclick=()=>{if(active())openHealth();};
      }
      el('totals').innerHTML=kinds.map(([id,label])=>`<span>${label} <b>${now[id].length}</b>${old?'<small>备份 '+old[id].length+'</small>':''}</span>`).join('');
      el('world').textContent+=' · '+now.width+' × '+now.height;
      if(now.houses.length||old?.houses.length){
        el('totals').insertAdjacentHTML('beforeend',`<span>双向关联 <b>${current.houses.size}</b>${old?'<small>备份 '+previous.houses.size+'</small>':''}</span>`);
      }
      el('only').disabled=!old;
      el('hint').textContent=(old?'同类同格合并显示，序号只在各自文件内有效。未确认两份文件的先后或实例身份。':
        '仅显示所选存档。备份未对照 · '+result.backup.error+'。')+'点击关联序号可定位。未确认关联的屋子不能判为空屋。';
      const grid=host.querySelector('.si-grid'),list=grid.querySelector('tbody'),size=40;
      let page=0;
      const show=(a,kind,map)=>{
        if(!a.length)return '无';
        const lines=kind==='doors'?'':a.map(n=>{
          const other=map[kind].get(n);
          if(!other)return '';
          const pet=kind==='houses';
          return `<button class="si-link" data-si-link="${other}" data-si-kind="${pet?'pets':'houses'}" title="定位关联记录">${a.length>1?'#'+n+' → ':''}${pet?'宠物':'屋'} #${other}</button>`;
        }).join('');
        return `${a.length} 条<small>${a.map(v=>'#'+v).join('、')}</small>${lines}${kind==='houses'&&a.some(n=>!map[kind].has(n))?'<small>有未确认关联</small>':''}`;
      };
      function render(){
        const filter=el('kind').value,only=el('only').checked;
        const q=el('find').value.toLowerCase().replaceAll('，',',').replace(/\s/g,'');
        const rows=groups.filter(g=>{
          if(filter&&filter!==g.kind||only&&g.same)return false;
          if(q.startsWith('#'))return [...g.current,...g.previous].some(n=>q==='#'+n);
          if(q.includes(','))return q===g.col+','+g.row;
          return [g.label,g.name,g.id].some(s=>s.toLowerCase().includes(q))||
            aliases[g.id]?.some(name=>name.includes(q));
        });
        el('prev').disabled=!page;
        el('next').disabled=(page+1)*size>=rows.length;
        el('nav').textContent=rows.length+' 组 · '+(page+1)+' / '+Math.max(1,Math.ceil(rows.length/size));
        list.innerHTML=rows.slice(page*size,(page+1)*size).map(g=>`<tr data-si-diff="${!!old&&!g.same}">
          <td>${escape(g.name)}<small>${escape(g.id)}</small></td><td>${g.col}, ${g.row}${g.on?'':' · 图外'}</td>
          <td>${show(g.current,g.kind,current)}</td><td>${old?show(g.previous,g.kind,previous):'—'}</td><td>${g.note}</td></tr>`).join('')||
          `<tr><td colspan="5" class="empty-state">${groups.length?'没有符合筛选条件的记录':'没有已识别的宠物、宠物屋或魔法门记录'}</td></tr>`;
        grid.scrollTop=0;
      }
      list.onclick=e=>{
        const b=e.target.closest('[data-si-link]');
        if(!b||!active())return;
        el('kind').value=b.dataset.siKind;el('find').value='#'+b.dataset.siLink;
        el('only').checked=false;page=0;render();
      };
      el('prev').onclick=()=>{if(page){page--;render();}};
      el('next').onclick=()=>{if(!el('next').disabled){page++;render();}};
      el('find').oninput=el('kind').onchange=el('only').onchange=()=>{page=0;render();};
      render();el('body').hidden=false;
    }catch(e){
      if(host.isConnected){el('hint').textContent=String(e?.message||e);el('hint').classList.add('gold');}
    }
  };
})();

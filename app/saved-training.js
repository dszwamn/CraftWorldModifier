// Stage an existing-skill preset in the same reviewed project as the other
// disk edits. Nothing is committed by selecting a person or running a preview.
(() => {
  'use strict';
  const text=s=>typeof s==='string'&&s.length>0;
  const unique=(a,key)=>Array.isArray(a)&&new Set(a.map(x=>x?.[key])).size===a.length;
  const key=s=>text(s)&&/^[a-zA-Z0-9_-]+$/.test(s);
  function catalog(r,source){
    if(!r?.ok)throw Error(r?.error||'读取居民和装备失败。');
    const good=r.file===source.file&&r.source_sha256===source.sha256&&r.read_only===true&&
      unique(r.profiles,'id')&&r.profiles.length===5&&r.profiles.every(p=>key(p.id)&&text(p.title)&&
        unique(p.skills,'id')&&p.skills.length&&p.skills.every(s=>key(s.id)&&text(s.title)))&&
      unique(r.slots,'key')&&r.slots.length===8&&r.slots.every(s=>key(s.key)&&text(s.title)&&text(s.class))&&
      unique(r.items,'id')&&r.items.every(i=>text(i.id)&&text(i.title)&&text(i.class)&&(i.available===null||
        Number.isInteger(i.available)&&i.available>=0&&i.available<=2147483647)&&
        (i.bonus==null||Number.isInteger(i.bonus)&&i.bonus>=0&&i.bonus<=255))&&
      unique(r.people,'serial')&&r.people.length<=4096&&r.people.every(p=>Number.isInteger(p.serial)&&p.serial>0&&
        p.serial<0xffffffff&&text(p.name)&&(p.capacity===undefined||window.CTWPack.validEstimate(p.capacity))&&
        unique(p.skills,'id')&&p.skills.every(s=>text(s.id)&&Number.isFinite(s.value))&&
        unique(p.equipment,'key')&&p.equipment.length===8&&p.equipment.every(g=>typeof g.id==='string'&&
          typeof g.protected==='boolean'&&r.slots.some(s=>s.key===g.key)));
    if(!good)throw Error('培养目录与所选世界不符，请刷新存档。');
    return r;
  }
  window.CTWSavedTraining=async({source,invoke,viewer,escape,active,plan,validPlan,checkProject,equal,finish})=>{
    viewer.innerHTML=`<section id="st-panel">
      <div class="sp-line sp-head"><strong>批量培养 · ${escape(source.file)}</strong>
        <label><input type="checkbox" id="st-raise"> 只提升，保留更高技能</label>
        <button class="btn" id="st-back">返回整合方案</button></div>
      <div id="st-body" hidden>
        <div class="sp-line sp-filters">
          <select id="st-profile" aria-label="培养方向"></select>
          <label>技能目标 <input id="st-level" type="number" min="0" max="100000" step="any" value="10"></label>
          <button class="btn" id="st-gear" aria-expanded="false">装备设置</button>
          <input id="st-search" type="search" placeholder="姓名、技能或 #序号" aria-label="搜索存档居民">
          <button class="btn" id="st-select">勾选筛选结果</button>
          <button class="btn" id="st-clear">清除选择</button>
        </div>
        <div id="st-slots" hidden></div>
        <div class="sp-scroll">
          <table class="v2-table"><thead><tr><th>选择</th><th>居民</th><th>已有技能</th><th>计划变化</th></tr></thead><tbody></tbody></table>
        </div>
        <div class="sp-line"><span id="st-count"></span>
          <button class="btn soft" id="st-check">核对培养</button>
          <button class="btn primary" id="st-add">加入整合方案</button>
        </div>
        <div id="st-stock" class="help"></div>
      </div>
      <div id="st-note" role="status" class="help">正在读取当前存档…</div>
    </section>`;
    const host=viewer.firstElementChild,el=k=>host.querySelector('#st-'+k);
    const current=()=>active()&&host.isConnected;
    const note=(s,warn=false)=>{el('note').textContent=s;el('note').classList.toggle('gold',warn);};
    el('back').onclick=()=>{if(current())finish(null);};
    try{
      const data=catalog(await invoke('read_saved_training',{source}),source);
      if(!current())return;
      if(!data.people.length){note('当前世界没有居民。');return;}
      const selected=new Set(),reserved=new Set((plan.residents||[]).map(d=>d.serial));
      const gear=new Map(),items=new Map(data.items.map(i=>[i.id,i]));
      const title=id=>id?(items.get(id)?.title||id):'空槽';
      const names=new Map(data.profiles.flatMap(p=>p.skills.map(s=>[s.id,s.title])));
      const skill=id=>names.get(id)||id;
      const fixed=el('profile');
      let busy=false,verified=null,visible=[];
      for(const p of data.profiles)fixed.add(new Option(p.title,p.id));
      fixed.add(new Option('仅换装',''));
      const profile=()=>data.profiles.find(p=>p.id===fixed.value);
      const controls=[];
      for(const slot of data.slots){
        const label=document.createElement('label'),sel=document.createElement('select');
        label.append(slot.title,sel);
        sel.dataset.stSlot=slot.key;sel.setAttribute('aria-label',slot.title);
        sel.add(new Option('保持原样',''));
        sel.add(new Option('卸下','-'));
        for(const item of data.items.filter(i=>i.class===slot.class)){
          const op=new Option(item.title+window.CTWPack.bonusLabel(item.bonus)+' · '+(item.available??'未知'),item.id);
          op.title=item.id;sel.add(op);
        }
        sel.onchange=()=>{
          if(sel.value)gear.set(slot.key,sel.value==='-'?null:sel.value);else gear.delete(slot.key);
          invalidate();
        };
        controls.push(sel);
        el('slots').append(label);
      }
      const request=()=>({serials:data.people.filter(p=>selected.has(p.serial)).map(p=>p.serial),
        ...(fixed.value&&el('raise').checked?{raise_only:true}:{}),
        profile:fixed.value||null,level:fixed.value?el('level').valueAsNumber:null,
        equipment:data.slots.filter(s=>gear.has(s.key)).map(s=>[s.key,gear.get(s.key)])});
      function edits(p,req){
        const changes=[],equipment=[];
        for(const s of profile()?.skills||[]){
          const prev=p.skills.find(a=>a.id===s.id);
          if(prev&&(!req.raise_only||prev.value<req.level)&&Math.abs(prev.value-req.level)>.05)changes.push({
            id:s.id,before:prev.value,requested:req.level,after:Math.fround(req.level)});
        }
        for(const [key,after] of req.equipment){
          const before=p.equipment.find(i=>i.key===key).id||null;
          if(before!==after)equipment.push({key,before,after});
        }
        return {changes,equipment};
      }
      const possible=req=>!!(req.serials.length&&req.serials.length<=40&&
        (req.profile?Number.isFinite(req.level)&&req.level>=0&&req.level<=100000:req.equipment.length));
      function cargo(p){
        if(!p.capacity)return '';
        const {base,carried,total}=p.capacity;
        const next=window.CTWPack.estimate(base,p.equipment.map(g=>{
          const id=gear.has(g.key)?gear.get(g.key):g.id;
          return id?items.get(id)?.bonus??null:0;
        }));
        const change=next!==total?' → '+(next??'待核对'):'';
        const alert=next!==null&&next<carried?' · 差 '+(carried-next)+' 格':'';
        return '已带 '+carried+' · 预计容量 '+(total??'待核对')+change+alert;
      }
      function paint(){
        const req=request(),query=el('search').value.trim().toLowerCase();
        visible=data.people.filter(p=>/^#\d+$/.test(query)?'#'+p.serial===query:
          [p.name,'#'+p.serial,...p.skills.flatMap(s=>[s.id,skill(s.id)])].join(' ').toLowerCase().includes(query));
        const skipped=new Map(verified?.training.skipped.map(s=>[s.serial,s.reason])||[]);
        const label=key=>data.slots.find(s=>s.key===key).title;
        host.querySelector('tbody').innerHTML=visible.map(p=>{
          const held=p.skills.map(s=>skill(s.id)+' '+Number(s.value.toFixed(4))).join('、')||'无';
          const checked=selected.has(p.serial),locked=reserved.has(p.serial);
          let desc=locked?'已有清单':!checked?'—':skipped.get(p.serial);
          if(!desc&&possible(req)){
            const {changes,equipment}=edits(p,req);
            desc=[...changes.map(c=>skill(c.id)+' → '+c.after),
              ...equipment.map(g=>label(g.key)+' · '+title(g.before)+' → '+title(g.after)+
                (p.equipment.find(v=>v.key===g.key).protected?'（需保留）':''))].join('、')||'无需调整';
            if(equipment.length&&p.capacity)desc+=' · '+cargo(p);
          }
          return `<tr><td><input type="checkbox" aria-label="选择 ${escape(p.name)} #${p.serial}" data-st-person="${p.serial}"
            ${checked?'checked':''} ${busy||locked?'disabled':''}></td><td>${escape(p.name)}<small>#${p.serial}</small></td>
            <td>${escape(held)}</td><td class="${checked&&!skipped.has(p.serial)?'gold':''}">${escape(desc||'请核对目标')}</td></tr>`;
        }).join('')||'<tr><td colspan="4">没有匹配的居民</td></tr>';
        el('count').textContent=`已选 ${selected.size} 人 · 显示 ${visible.length} / ${data.people.length} 人`;
        for(const node of [fixed,el('search'),el('gear'),...controls])node.disabled=busy;
        el('select').disabled=busy||!visible.some(p=>!reserved.has(p.serial)&&!selected.has(p.serial));
        el('clear').disabled=busy||!selected.size;
        el('raise').disabled=el('level').disabled=busy||!fixed.value;
        el('gear').textContent='装备设置'+(gear.size?' · '+gear.size:'');
        el('check').disabled=busy||!possible(req);
        el('add').disabled=busy||!verified?.training.changed;
      }
      function invalidate(){
        verified=null;el('stock').textContent='';
        const target=profile();
        note(target?'仅调整已持有的'+target.skills.map(s=>s.title).join('、')+'技能，差值不超过 0.05 时保留原值。每次最多 40 人。':
          '只调整指定装备槽。卸下的装备返还库存，保留带附属值的槽位。');
        paint();
      }
      el('gear').onclick=()=>{
        el('slots').hidden=!el('slots').hidden;
        el('gear').setAttribute('aria-expanded',String(!el('slots').hidden));
      };
      el('select').onclick=()=>{
        const next=visible.filter(p=>!reserved.has(p.serial)&&!selected.has(p.serial));
        if(next.length+selected.size>40){note('勾选后将超过 40 人，请先缩小筛选范围。',true);return;}
        for(const p of next)selected.add(p.serial);
        invalidate();
      };
      el('clear').onclick=()=>{selected.clear();invalidate();};
      host.querySelector('tbody').onchange=e=>{
        const box=e.target.closest('[data-st-person]');
        if(!box||busy||box.disabled)return;
        if(box.checked&&selected.size>=40){box.checked=false;note('每批最多选择 40 人。',true);return;}
        selected[box.checked?'add':'delete'](Number(box.dataset.stPerson));
        invalidate();
      };
      el('raise').onchange=fixed.onchange=el('level').oninput=invalidate;
      el('search').oninput=()=>{paint();host.querySelector('.sp-scroll').scrollTop=0;};
      el('check').onclick=async()=>{
        const req=request();
        if(busy||!current()||!possible(req))return;
        verified=null;busy=true;paint();el('stock').textContent='';note('正在逐人核对技能、装备和整合后的库存…');
        try{
          const r=await invoke('preview_saved_training',{source,request:req,plan});
          if(!current())return;
          if(!r?.ok)throw Error(r?.error||'培养方案无法核对。');
          const t=r.training;
          const fail=()=>{throw Error('培养记录与已选居民、目标或原档不一致。');};
          if(r.read_only!==true||!equal(req,t?.request)||!equal(req,request())||t.file!==source.file||
             t.source_sha256!==source.sha256||!Number.isInteger(t.changed)||t.changed<0||
             !unique(t.skipped,'serial')||t.changed+t.skipped.length!==req.serials.length)fail();
          const docs=t.changed?r.project?.plan?.residents?.slice(plan.residents?.length||0):[];
          if(!Array.isArray(docs)||docs.length!==t.changed||!t.changed&&r.project!==null)fail();
          let pos=0;
          for(const p of data.people.filter(p=>selected.has(p.serial))){
            const {changes,equipment}=edits(p,req);
            if(!changes.length&&!equipment.length){
              if(!t.skipped.some(s=>s.serial===p.serial&&text(s.reason)))fail();
              continue;
            }
            const d=docs[pos++];
            if(!d||d.serial!==p.serial||!equal(changes,d.changes)||!equal(equipment,d.equipment||[])||
                equipment.some(g=>p.equipment.find(v=>v.key===g.key).protected))fail();
          }
          if(pos!==t.changed)fail();
          if(req.raise_only){
            const high=data.people.filter(p=>selected.has(p.serial)).flatMap(p=>profile().skills.flatMap(s=>{
              const v=p.skills.find(x=>x.id===s.id)?.value;
              return v>req.level?[{serial:p.serial,id:s.id,value:v}]:[];
            }));
            if(!equal(high,t.preserved))fail();
          }
          if(t.changed){
            const target={...plan,residents:[...(plan.residents||[]),...docs]};
            if(!validPlan(target))fail();
            const project=checkProject(r,target);
            el('stock').textContent='整合后换装库存 · '+(project.resident_stock.map(s=>title(s.id)+' '+s.before+' → '+s.after).join('、')||'无净变化');
          }
          verified=r;
          note(`核对完成 · ${t.changed} 人有变化，${t.skipped.length} 人无需调整。`+(req.raise_only?'保留 '+t.preserved.length+' 项较高技能。':'')+(t.changed?'加入整合方案后可以撤销。':''));
        }catch(e){if(current())note(String(e?.message||e),true);}
        finally{busy=false;if(current())paint();}
      };
      el('add').onclick=()=>{
        if(!current()||busy||!verified?.training.changed)return;
        if(!equal(request(),verified.training.request)){invalidate();return;}
        finish(verified);
      };
      el('body').hidden=false;invalidate();
    }catch(e){if(current())note(String(e?.message||e),true);}
  };
})();

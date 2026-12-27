// Editing a plan does not apply it to the game. The Rust review reads a
// fresh roster and rejects a stale worker, skill value or equipment catalog.
(() => {
  'use strict';
  const hash=v=>typeof v==='string' && /^[0-9a-f]{64}$/.test(v);
  const present=(obj,k)=>Object.prototype.hasOwnProperty.call(obj,k);
  const amount=n=>n==null?'无':String(Math.round(n*1000)/1000);
  const units=(n,min=0,max=256)=>Number.isInteger(n)&&n>=min&&n<=max;
  const bonusLabel=v=>v===null?' · 容量待核对':units(v,1,255)?' · 容量 +'+v:'';
  function estimate(base,items){
    if(!units(base,1))return null;
    const extra=items.filter(n=>n!==0);
    if(extra.length>1||extra.length===1&&!units(extra[0],1,255))return null;
    const total=base+(extra[0]||0);
    return total<=256?total:null;
  }
  function validEstimate(c){
    return c&&units(c.carried)&&(c.base===null||units(c.base,1))&&(c.bonus===null||units(c.bonus,0,255))&&
      estimate(c.base,[c.bonus])===c.total;
  }
  window.CTWPack={estimate,validEstimate,bonusLabel};
  window.CTWResidentPlan=({name_key,pid,name,invoke,escape,dialog,isCurrent,slotLabel,disk=null,draft=null,
    editable=()=>false,onApplied=()=>{}})=>{
    const identity=disk?{source:disk.source,serial:disk.serial}:{name_key};
    const readFrame=()=>invoke(disk?'read_saved_resident_plan':'read_resident_plan',identity);
    dialog(disk?'存档居民 · 个人方案':'个人培养方案',`<section id="resident-plan">
      <div class="rp-line"><strong>${escape(name)}</strong><span id="rp-count" class="help"></span>
        ${disk?'<button class="btn soft" id="rp-trial" title="将已核对的技能、装备和库存变化一起放入独立工作档" hidden>新建副本槽</button><button class="btn" id="rp-back">返回名单</button>':'<button class="btn soft" id="rp-transfer" title="手动选择存档和居民，按目标库存重新核对" hidden>带到存档…</button>'}
        <button class="btn" id="rp-refresh">重新读取</button><button class="btn soft" id="rp-import" disabled>导入方案…</button>
        <input id="rp-file" type="file" accept=".json,application/json" hidden></div>
      <div class="rp-columns" hidden>
        <div><h4>个人技能</h4>
          <div class="rp-line rp-add"><select id="rp-choose" aria-label="新增技能"></select><button class="btn soft" id="rp-add">添加</button></div>
          <div id="rp-skills"></div></div>
        <div><h4>装备槽${disk?'<span id="rp-pack" role="status" hidden></span><button class="btn" id="rp-bags" title="两个饰品槽只列出有容量加成的装备，同时保留空槽和原有选择" aria-pressed="false" hidden>只看背包</button><button class="btn" id="rp-swap" hidden>互换饰品</button>':''}</h4><div id="rp-gear"></div></div>
      </div>
      <div class="rp-line rp-buttons"><span id="rp-summary" class="help"></span>
        <div class="segmented" id="rp-tabs" hidden>
          <button id="rp-changes">变更</button>
          <button id="rp-stock">装备估算</button>
          <button id="rp-observe">复查本局</button>
        </div>
        <button class="btn" id="rp-reset" disabled>重置方案</button>
        <button class="btn soft" id="rp-review" disabled>核对差异</button>
        <button class="btn primary" id="rp-export" disabled>导出方案</button>
        ${disk?'':'<button class="btn soft" id="rp-apply" hidden>应用到本局…</button><button class="btn" id="rp-cancel" hidden>取消</button><button class="btn primary" id="rp-confirm" hidden>确认应用</button>'}
        ${disk?'<label class="copy-keep" hidden title="另存当前世界的原档，自动保存后仍可复核"><input id="rp-keep" type="checkbox">保留原档</label><button class="btn soft" id="rp-copy" hidden>导出技能副本</button><button class="btn" id="rp-verify" hidden>复查副本</button>':''}</div>
      <div id="rp-diff" hidden></div><div id="rp-status" role="status"></div>
      <div class="help" id="rp-help">方案只保存技能与装备变更，导入时重新核对。本局只读，不扣库存。</div>
    </section>`);
    const host=document.getElementById('resident-plan'),el=k=>host.querySelector('#rp-'+k);
    const active=()=>host.isConnected && isCurrent();
    const status=(s,error=false)=>{el('status').textContent=s;el('status').classList.toggle('gold',error);};
    let working=false,view=null,stamp='',choices=new Map(),skills=new Map(),equipment=new Map(),confirmed=null;
    let references=new Map();
    let displayed=null,confirming=null,reserved=new Set();
    let stockById=null,bagsOnly=false;
    if(disk){
      el('observe').hidden=true;
      el('back').onclick=()=>{if(!working&&active())disk.back();};
      el('help').textContent=disk.source.file+' · 换装会核对库存。新增技能需要同一存档中有一致的同名记录。只在副本中生效。';
    }else if(editable()){
      el('help').textContent='先核对技能与换装库存。只有确认应用到本局后才会生效。';
    }
    const help=el('help').textContent;
    const accessories=['item_1','item_2'];
    const isBag=id=>view?.pack&&present(view.pack.bonuses,id)&&units(view.pack.bonuses[id],1,255);
    function packStatus(){
      const out=el('pack'),data=view?.pack;
      out.hidden=!data;
      if(!data)return;
      const read=proposed=>estimate(data.base,view.slots.map(s=>{
        const id=proposed?equipment.get(s.key):s.current;
        return s.unavailable?null:id&&present(data.bonuses,id)?data.bonuses[id]:0;
      }));
      const old=read(false),after=read(true),short=after!==null&&after<data.carried;
      const value=n=>n===null?'待核对':n;
      out.classList.toggle('gold',short||after===null);
      out.textContent='已带 '+data.carried+' · 预计容量 '+value(old)+(old!==after?' → '+value(after):'')+
        (short?' · 差 '+(data.carried-after)+' 格':'');
      out.title='本机基础容量 '+value(data.base)+'，按单件装备加成估算。多个加成或资料不完整时不推断实际容量。';
    }
    function canSwap(){
      return disk&&view&&accessories.every(k=>!reserved.has(k)&&view.slots.some(s=>s.key===k&&!s.unavailable&&s.class==='item'))&&
        equipment.get('item_1')!==equipment.get('item_2');
    }
    function targets(){
      const out={skills:[],equipment:[]};
      for(const [id,v] of skills){
        const before=view.skills[id];
        if(v===null){if(present(view.skills,id)) out.skills.push([id,null]);continue;}
        const n=Number(v);
        if(v===''||!Number.isFinite(n)||n<0||n>100000) return null;
        if(n!==before) out.skills.push([id,n]);
      }
      for(const slot of view.slots){
        const id=equipment.get(slot.key);
        if(!slot.unavailable && id!==slot.current) out.equipment.push([slot.key,id]);
      }
      return out;
    }
    function canApply(r){
      if(disk||!active()||!editable()||!r?.changes.length||r.can_apply!==true||
        r.apply_blocked||view?.unresolved||typeof r.apply_key!=='string'||
        !/^[0-9a-f]+-[0-9a-f]+-[0-9a-f]+$/.test(r.apply_key)||r.stamp!==stamp||
        r.pid!==pid||r.name_key!==name_key||r.executed!==false||!sameChanges(r)||!sameRehearsal(r))return false;
      const proposal=targets();
      if(!proposal||['skills','equipment'].some(k=>proposal[k].length!==r.plan[k].length||
        r.plan[k].some(([id,value])=>!proposal[k].some(([i,n])=>id===i&&value===n))))return false;
      if(r.changes.length>1&&r.changes.some(c=>c.section==='skill'&&c.op!=='set'))return false;
      return r.rehearsal.stock.every(s=>{
        const limit=s.available===s.remaining?2_000_000_000:99_999;
        return s.missing===0&&units(s.available,0,limit)&&units(s.remaining,0,limit);
      });
    }
    function controls(){
      const ready=!!view&&!working;
      const plan=view&&targets(),total=plan?plan.skills.length+plan.equipment.length:0;
      el('refresh').disabled=working;
      el('import').disabled=!ready;
      el('add').disabled=!ready || !el('choose').value;
      el('choose').disabled=!ready || !el('choose').options.length;
      el('review').disabled=!ready || !total;
      el('reset').disabled=!ready || !!plan&&!total;
      el('export').disabled=!ready || !confirmed?.changes.length;
      if(disk){
        packStatus();
        el('bags').disabled=!ready;
        el('bags').hidden=!view?.pack||!view.slots.some(s=>accessories.includes(s.key)&&!s.unavailable&&
          Object.values(view.items).some(i=>i.class===s.class&&isBag(i.id)));
        el('back').disabled=working;
        el('swap').hidden=!canSwap();
        el('swap').disabled=!ready;
        el('copy').textContent=confirmed?.plan.equipment.length?'导出居民副本':'导出技能副本';
        el('keep').disabled=!ready||!confirmed?.copy;
        el('keep').parentElement.hidden=!confirmed?.copy;
        if(!confirmed?.copy)el('keep').checked=false;
        for(const key of ['copy','verify','trial']){
          el(key).hidden=!confirmed?.copy;
          el(key).disabled=!ready||!confirmed?.copy;
        }
      }else{
        const allowed=canApply(confirmed);
        if(!allowed||confirming!==confirmed)confirming=null;
        const asking=!!confirming;
        el('apply').hidden=!allowed||asking;
        el('apply').disabled=!ready||!allowed;
        el('cancel').hidden=el('confirm').hidden=!asking;
        el('cancel').disabled=el('confirm').disabled=!ready||!asking;
        for(const k of ['reset','review','export'])el(k).hidden=asking;
        el('observe').hidden=asking;
        el('transfer').hidden=asking||!confirmed?.changes.length||!slotLabel||!window.CTWSaveBasics?.chooseWorld||!window.CTWSavedResidents;
        el('transfer').disabled=!ready||!confirmed?.changes.length;
      }
      el('summary').hidden=!!displayed;
      el('tabs').hidden=!displayed;
      el('stock').hidden=!displayed?.rehearsal.stock.length;
      for(const b of el('tabs').children)b.disabled=!ready||!displayed;
      el('summary').textContent=!view?'':plan?'技能变更 '+plan.skills.length+' 项 · 装备变更 '+plan.equipment.length+' 项':'技能数值需为 0 至 100000';
      host.querySelector('.rp-columns').inert=working;
      host.querySelector('.rp-columns').hidden=!view;
    }
    function invalidate(){
      confirming=confirmed=displayed=null;el('help').textContent=help;el('diff').hidden=true;el('diff').replaceChildren();status('');controls();
    }
    function clearFrame(){
      view=null;stamp='';choices.clear();skills.clear();equipment.clear();reserved.clear();
      stockById=null;bagsOnly=false;
      el('count').textContent='';
      for(const key of ['skills','gear','choose'])el(key).replaceChildren();
      invalidate();
    }
    function skillRows(){
      const box=el('skills'),select=el('choose');
      box.replaceChildren();select.replaceChildren();
      for(const [id,title] of choices){
        if(!skills.has(id)){
          const reason=references.get(id);
          const option=new Option(title+(reason?' · 仅方案':references.has(id)?' · 可核对':''),id);
          option.title=reason||'';
          select.add(option);
        }
      }
      for(const [id,v] of skills){
        const row=document.createElement('div'),known=choices.has(id),exists=present(view.skills,id),removed=v===null;
        row.className='rp-skill';
        const title=choices.get(id)||id;
        row.innerHTML=`<label for="rps-${escape(id)}" title="${escape(references.get(id)||'')}">${escape(title)}<small>${exists?'原值 '+amount(view.skills[id]):references.get(id)?'新增 · 仅方案':'新增'}</small></label>
          <input type="number" min="0" max="100000" step="any" id="rps-${escape(id)}" aria-label="${escape(title)}目标值">
          <button class="btn"></button>`;
        const field=row.querySelector('input'),button=row.querySelector('button');
        field.dataset.rpSkill=id;field.value=removed?'':v;field.disabled=removed||!known;
        field.placeholder=removed?'已移除':'数量';
        field.oninput=()=>{skills.set(id,field.value);invalidate();};
        button.dataset.rpToggle=id;button.disabled=!known;
        button.textContent=!known?'只读':removed?'恢复':exists?'移除':'取消';
        button.onclick=()=>{
          if(exists) skills.set(id,removed?String(view.skills[id]):null);
          else skills.delete(id);
          skillRows();invalidate();
        };
        box.append(row);
      }
      if(!box.childElementCount) box.textContent='暂无个人技能，可从上方添加。';
    }
    function gearRows(){
      const box=el('gear');box.replaceChildren();
      if(disk){
        el('bags').setAttribute('aria-pressed',String(bagsOnly));
        el('bags').textContent=bagsOnly?'全部饰品':'只看背包';
      }
      const items=Object.values(view.items).sort((a,b)=>a.name.localeCompare(b.name,'zh-CN')||a.id.localeCompare(b.id));
      for(const slot of view.slots){
        const line=document.createElement('label');
        const value=slot.unavailable?'未识别':(view.items[slot.current]?.name||'空');
        const protectedSlot=reserved.has(slot.key);
        line.innerHTML=`<span>${escape(slot.title)}${protectedSlot?' · 仅方案':''}<small title="${escape(value)}">${escape(value)}</small></span>`;
        if(protectedSlot)line.title='这个槽位还有附属值，换装仅支持方案演练。';
        const select=document.createElement('select');select.dataset.rpSlot=slot.key;
        select.setAttribute('aria-label',slot.title);
        select.add(new Option(slot.unavailable?'保留未识别装备':'空槽',''));
        if(!slot.unavailable) for(const item of items) {
          if(item.class!==slot.class)continue;
          if(bagsOnly&&accessories.includes(slot.key)&&!isBag(item.id)&&
            slot.current!==item.id&&equipment.get(slot.key)!==item.id)continue;
          const label=item.name===item.id?item.id:item.name+' · '+item.id;
          const stock=stockById?' · 库存 '+(stockById[item.id]??'待核对'):'';
          const extra=view.pack&&present(view.pack.bonuses,item.id)?bonusLabel(view.pack.bonuses[item.id]):'';
          const opt=new Option((extra?item.name+extra:label)+stock,item.id);
          opt.title=label+extra+stock;select.add(opt);
        }
        select.value=equipment.get(slot.key)??'';
        select.disabled=slot.unavailable;
        select.onchange=()=>{equipment.set(slot.key,select.value||null);invalidate();};
        line.append(select);box.append(line);
      }
    }
    function restore(plan){
      skills=new Map(Object.entries(view.skills).map(([id,n])=>[id,String(n)]));
      equipment=new Map(view.slots.map(slot=>[slot.key,slot.current]));
      if(plan){
        for(const [id,n] of plan.skills)skills.set(id,n==null?null:String(n));
        for(const [slot,id] of plan.equipment)equipment.set(slot,id);
      }
      skillRows();gearRows();invalidate();
    }
    function differences(changes){
      const box=el('diff');box.hidden=!changes.length;
      const labels={add:'添加',set:'调整',remove:'移除',equip:'换装',clear:'清空'};
      box.innerHTML=changes.map(row=>{
        const label=labels[row.op]||'变化';
        const display=side=>{
          if(row.section==='skill')return amount(row[side]);
          const name=side==='before'?row.from_name:row.to_name;
          return name||row[side]||'空';
        };
        return `<div><span>${label} · ${escape(row.title)}</span><b>${escape(display('before'))} → ${escape(display('after'))}</b></div>`;
      }).join('');
    }
    function tab(selected){
      for(const b of el('tabs').children){
        b.classList.toggle('active',b===el(selected));
        b.setAttribute('aria-pressed',String(b===el(selected)));
      }
      el('diff').scrollTop=0;
      el('diff').classList.toggle('rp-stock-list',selected==='stock');
    }
    function showDifferences(){
      if(!displayed)return;
      tab('changes');
      const {changes,rehearsal:p}=displayed;
      differences(changes);
      el('help').textContent='居民副本已回退 · 技能 '+p.skills_before+' → '+p.skills_after+
        ' · 已识别的装备槽占用 '+p.occupied_before+' → '+p.occupied_after+'。本局未变更。';
      if(disk){
        const doc=displayed.copy?.document;
        const label=doc?.equipment?'居民副本 · 库存净变动 '+(doc.inventory?.length||0)+' 种':'技能副本';
        el('help').textContent=doc?label+'已逐字节回退验证。另存世界文件和清单，原档保持不变。':
          (displayed.copy_blocked||'无法完整保存此次变更。')+'仅可导出个人方案。';
      }
    }
    function showStock(){
      if(!displayed)return;
      tab('stock');
      const rows=displayed.rehearsal.stock;
      const count=n=>n===null?'未知':String(n);
      el('diff').innerHTML=rows.map(s=>{
        const result=s.missing===null?'库存未知':s.missing?'缺 '+s.missing+' 件':'预计余 '+s.remaining;
        const name=view.items[s.id].name;
        return `<div data-rp-balance="${escape(s.id)}"><span title="${escape(s.id)}">${escape(name)}</span>
          <span>库存 ${count(s.available)}</span><span>卸下 ${s.take_off} · 穿戴 ${s.put_on}</span>
          <span>复用 ${s.reuse} · 需取 ${s.need}</span><b>${result}</b></div>`;
      }).join('');
      el('help').textContent='按卸下的装备可直接复用估算。库存取自核对时的本局读数，未扣除物品。';
      if(disk)el('help').textContent=displayed.copy?
        '先复用卸下的装备，剩余差额计入副本库存。原档保持不变。':
        '按卸下装备可复用估算。库存来自所选世界文件，未扣除物品。';
    }
    function showObservation(){
      if(!displayed||disk)return;
      task(async()=>{
        status('正在复查本局居民…');
        const data=await invoke('read_resident_plan',{name_key});
        if(!active())return;
        const now=checkedFrame(data);
        // Re-read only on request. Keep the original baseline and target
        // separate so natural changes never become the next plan.
        if(data.stamp!==stamp)confirmed=null;
        const counts=[0,0,0,0];
        const labels=['符合目标','仍为原值','其他值','未确认'];
        const rows=displayed.changes.map(c=>{
          const skill=c.section==='skill';
          const slot=skill?null:now.slots.find(s=>s.key===c.id);
          const unknown=skill?!data.skill_options.some(([id])=>id===c.id):
            !slot||slot.unavailable||slot.class!==view.slots.find(s=>s.key===c.id)?.class||
            (c.after!==null&&now.items[c.after]?.class!==slot.class);
          const current=skill?(present(now.skills,c.id)?now.skills[c.id]:null):slot?.current;
          const i=unknown?3:current===c.after?0:current===c.before?1:2;
          counts[i]++;
          const value=(v,frame)=>skill?amount(v):v===null?'空':frame.items[v]?.name||v;
          const read=unknown?'未确认':value(current,now);
          return `<div data-rp-result="${i}"><span>${labels[i]} · ${escape(c.title)}</span>
            <b>${escape(read)} / ${escape(value(c.after,view))}</b></div>`;
        });
        tab('observe');
        el('diff').innerHTML=rows.join('');
        status(labels.map((label,i)=>label+' '+counts[i]).join(' · '));
        el('help').textContent='显示本局读数 / 方案目标。'+(data.stamp!==stamp?'居民数据已有变化，请重新读取后再导出。':'')+'读数相同不能确认方案已应用。';
      });
    }
    async function task(work){
      if(working || !host.isConnected)return;
      if(!active()) {clearFrame();status('选择或本局已变化，请重新打开方案。',true);return;}
      working=true;controls();
      try{await work();}
      catch(e){if(active()){invalidate();status(String(e?.message||e),true);}}
      finally{
        working=false;
        if(host.isConnected){
          if(!active()){clearFrame();status('居民或本局已变化，请重新选择。',true);}
          controls();
        }
      }
    }
    function validate(r){
      if(!r?.ok) throw Error(r?.error||'未能读取居民数据');
      if(r.read_only!==true||r.name_key!==name_key||r.pid!==pid||!hash(r.stamp)){
        clearFrame();throw Error(disk?'存档或居民已变化，请重新选择。':'居民或进程已变化，请重新选择。');
      }
    }
    function checkedFrame(data){
        validate(data);
        const f=data.frame;
        if(disk&&f?.pack!==undefined){
          const p=f.pack;
          if(!p||!units(p.carried)||!(p.base===null||units(p.base,1))||!p.bonuses||
            typeof p.bonuses!=='object'||Array.isArray(p.bonuses)||
            !Object.values(p.bonuses).every(n=>n===null||units(n,1,255)))throw Error('背包容量资料不完整，请重新读取。');
        }
        if(!Array.isArray(f?.slots)||f.slots.length!==8 || !f.items || !f.skills ||
          new Set(f.slots.map(s=>s.key)).size!==8 ||
          !f.slots.every(s=>s.key && s.class && typeof s.unavailable==='boolean' &&
            (s.current===null || !s.unavailable&&f.items[s.current]?.class===s.class)) ||
          f.unresolved!==f.slots.filter(s=>s.unavailable).length ||
          !Object.entries(f.items).every(([k,it])=>k&&it?.id===k&&typeof it.name==='string'&&it.name&&it.class)||
          !Object.values(f.skills).every(Number.isFinite)||
          !Array.isArray(data.skill_options)||!data.skill_options.length||
          new Map(data.skill_options).size!==data.skill_options.length)throw Error('技能或装备数据不完整');
        return f;
    }
    function read(){
      return task(async()=>{
        clearFrame();status('正在核对居民与装备…');
        const data=await readFrame();
        if(!active())return;
        const frame=checkedFrame(data);
        if(disk&&(!Array.isArray(data.reserved_slots)||!data.reserved_slots.every(k=>frame.slots.some(s=>s.key===k))||
            new Set(data.reserved_slots).size!==data.reserved_slots.length))throw Error('存档装备槽保护信息不完整');
        if(disk&&data.equipment_stock!==undefined){
          const stock=data.equipment_stock;
          if(!stock||typeof stock!=='object'||Array.isArray(stock)||Object.keys(stock).length!==Object.keys(frame.items).length||
            !Object.keys(frame.items).every(k=>present(stock,k)&&(stock[k]===null||units(stock[k],0,2147483647))))
            throw Error('装备库存与当前存档不符，请重新读取。');
          stockById=stock;
        }
        reserved=new Set(disk?data.reserved_slots:[]);
        references=new Map(disk?(data.references||[]).map(r=>[r.id,r.reason]):[]);
        view=frame;stamp=data.stamp;choices=new Map(data.skill_options);
        el('count').textContent=`原有技能 ${Object.keys(view.skills).length} 项 · 8 个装备槽 · ${Object.keys(view.items).length} 项可识别装备`;
        restore();
        if(view.unresolved)status('有 '+view.unresolved+' 个槽未识别，方案将保持原样。',true);
      });
    }
    function sameChanges({plan,changes}){
      const checked=new Set();
      let index=0;
      for(const [key,section] of [['skills','skill'],['equipment','equipment']]){
        for(const [id,value] of plan[key]){
          const c=changes[index++];
          if(checked.has(section+':'+id)||c?.section!==section||c.id!==id||c.after!==value||c.before===value)return false;
          checked.add(section+':'+id);
          if(section==='skill'){
            if(!choices.has(id)||c.before!==(present(view.skills,id)?view.skills[id]:null)||
              (value!==null&&(!Number.isFinite(value)||value<0||value>100000))||
              c.op!==(c.before===null?'add':value===null?'remove':'set'))return false;
          }else{
            const slot=view.slots.find(s=>s.key===id);
            if(!slot||slot.unavailable||c.before!==slot.current||c.op!==(value===null?'clear':'equip')||
              (value!==null&&view.items[value]?.class!==slot.class))return false;
          }
        }
      }
      return index===changes.length;
    }
    function sameRehearsal({changes,rehearsal:r}){
      if(r?.scope!=='resident_copy'||r.restored!==true||!Array.isArray(r.stock))return false;
      const pool=new Map();
      const count=(key,i)=>{
        if(key===null)return;
        if(!pool.has(key))pool.set(key,[0,0]);
        pool.get(key)[i]++;
      };
      let skills=Object.keys(view.skills).length,occupied=view.slots.filter(s=>s.current!==null).length;
      if(r.skills_before!==skills||r.occupied_before!==occupied)return false;
      for(const c of changes){
        const delta=Number(c.after!==null)-Number(c.before!==null);
        if(c.section==='skill')skills+=delta;
        else{occupied+=delta;count(c.before,0);count(c.after,1);}
      }
      if(r.skills_after!==skills||r.occupied_after!==occupied||r.stock.length!==pool.size)return false;
      for(const line of r.stock){
        if(!line||!pool.has(line.id))return false;
        const [take,put]=pool.get(line.id),need=Math.max(0,put-take),n=line.available;
        pool.delete(line.id);
        if(!(n===null||Number.isInteger(n)&&n>=0&&n<=2147483647)||
           line.take_off!==take||line.put_on!==put||line.reuse!==Math.min(take,put)||line.need!==need||
           line.missing!==(n===null?null:Math.max(0,need-n))||
           line.remaining!==(n===null||n<need?null:n+take-put))return false;
      }
      return !pool.size;
    }
    function review(file,exporting=false){
      if(!view || exporting&&!confirmed)return;
      task(async()=>{
        const prior=confirmed;
        confirmed=null;
        if(file && file.size>65536)throw Error('培养方案超过 64 KB');
        const raw=file?await file.text():null;
        if(!active())return;
        status(exporting?'正在核对并导出…':'正在读取当前数据并核对…');
        const plan=exporting?prior.plan:file?null:targets();
        if(!file&&!plan)throw Error('请先核对技能目标值');
        const args={...identity,stamp,plan};
        const r=exporting?await invoke(disk?'export_saved_resident_plan':'export_resident_plan',{...args,revision:prior.revision}):
          await invoke(disk?'preview_saved_resident_plan':'preview_resident_plan',{...args,document:raw});
        if(!active())return;
        validate(r);
        if(r.stamp!==stamp){clearFrame();throw Error('居民数据已变化，请重新读取。');}
        if(r.executed!==false || !hash(r.revision) || !Array.isArray(r.changes) ||
           !Array.isArray(r.plan?.skills)||!Array.isArray(r.plan?.equipment) ||
           r.changes.length!==r.plan.skills.length+r.plan.equipment.length||!sameChanges(r)||!sameRehearsal(r)) throw Error('方案与当前数据不符，请重新读取。');
        if(!file && ['skills','equipment'].some(k=>JSON.stringify(r.plan[k])!==JSON.stringify(plan[k]))) {
          throw Error('返回方案与当前选择不一致，请重新核对。');
        }
        if(exporting){
          if(r.revision!==prior.revision || !r.path || JSON.stringify(r.rehearsal)!==JSON.stringify(prior.rehearsal))throw Error('导出结果与上次核对不一致。');
          if(disk)confirmed=prior;
          status('方案已保存 · '+r.path);return;
        }
        if(r.copy && (!disk || r.copy_blocked || !validCopy(r.copy,r.changes,r.rehearsal)))throw Error('居民副本与原值、目标或存档不符。');
        if(file) restore(r.plan);
        if(!r.changes.length){invalidate();status('方案与当前居民一致。');return;}
        confirmed=displayed=r;
        const stock=r.rehearsal.stock;
        const missing=stock.reduce((n,s)=>n+(s.missing||0),0);
        const unknown=stock.filter(s=>s.available===null).length;
        el('changes').textContent='变更 '+r.changes.length;
        el('stock').textContent='装备估算 '+stock.length;
        showDifferences();
        const reason=!disk&&editable()&&r.apply_blocked;
        status('已核对 '+r.changes.length+' 项差异'+(missing?' · 预计缺 '+missing+' 件':'')+
          (unknown?' · '+unknown+' 种库存未知':'')+'，未改动居民。'+(reason||''),!!(missing||unknown||reason));
      });
    }
    function validCopy(copy,changes,rehearsal){
      const d=copy?.document;
      const skill=changes.filter(c=>c.section==='skill'),gear=changes.filter(c=>c.section==='equipment');
      const slots=d?.equipment===undefined?[]:d.equipment,inventory=d?.inventory===undefined?[]:d.inventory;
      const stock=rehearsal.stock.filter(s=>s.available!==s.remaining);
      const valid=n=>Number.isInteger(n)&&n>=0&&n<=2_000_000_000;
      const delta=gear.reduce((n,c)=>n+(c.after||'').length-(c.before||'').length,0)+
        skill.reduce((n,c)=>n+(c.op==='add'?1:c.op==='remove'?-1:0)*(13+c.id.length),0);
      const flex=delta!==0||skill.some(c=>c.op!=='set');
      return hash(copy?.revision)&&copy.verified_rollback===true&&d?.format===(flex?'ctw-resident-copy/3':gear.length?'ctw-resident-copy/2':'ctw-resident-copy/1')&&
        d.length_delta===(flex?delta:undefined)&&
        d.file===disk.source.file&&d.source_sha256===disk.source.sha256&&d.serial===disk.serial&&
        hash(d.copy_sha256)&&d.copy_sha256!==d.source_sha256&&Array.isArray(d.changes)&&
        d.changes.length===skill.length&&changes.length>0&&skill.every((c,i)=>{
          const target=d.changes[i];
          return target?.id===c.id&&target.before===c.before&&target.requested===c.after&&
            (c.op==='remove'?target.after===null&&c.before!==null:
              Math.fround(c.after)===target.after&&target.after!==c.before&&(target.after!==0||c.after===0));
        })&&Array.isArray(slots)&&slots.length===gear.length&&gear.every((c,i)=>
          !reserved.has(c.id)&&slots[i]?.key===c.id&&slots[i].before===c.before&&slots[i].after===c.after)&&
        rehearsal.stock.every((s,i)=>valid(s.available)&&valid(s.remaining)&&s.missing===0&&(!i||s.id>rehearsal.stock[i-1].id))&&
        Array.isArray(inventory)&&inventory.length===stock.length&&stock.every((s,i)=>
          inventory[i]?.id===s.id&&inventory[i].before===s.available&&inventory[i].after===s.remaining);
    }
    function standalone(verify){
      if(!disk||!confirmed?.copy)return;
      const prior=confirmed,keep=!verify&&el('keep').checked;
      task(async()=>{
        const label=prior.plan.equipment.length?'居民副本':'技能副本';
        status((verify?'正在复查':'正在另存')+label+'…');
        const r=await invoke(verify?'verify_saved_resident_copy':'export_saved_resident_copy',
          {...identity,stamp,plan:prior.plan,revision:prior.revision,copy_revision:prior.copy.revision,...(keep?{keep_original:true}:{})});
        if(!active())return;
        if(r?.cancelled){status('已取消选择。');return;}
        if(!r?.ok)throw Error(r?.error||'无法核对'+label);
        if(r.read_only!==true||r.executed!==false||
           !window.CTWCopyFilesMatch(r,disk.source.file,'resident-project.json',verify?r.original_path!=null:keep)||
           !validCopy(r.copy,prior.changes,prior.rehearsal)||r.copy.revision!==prior.copy.revision||
           r.copy.document.copy_sha256!==prior.copy.document.copy_sha256)throw Error(label+'与预览不一致，请重新核对。');
        status((verify?'副本与预览一致 · ':'已另存'+label+' · ')+(r.original_path?'已保留原档 · ':'')+r.save_path);
      });
    }
    if(disk){
      el('bags').onclick=()=>{
        if(working||!active()||!view||el('bags').hidden)return;
        bagsOnly=!bagsOnly;gearRows();
      };
      el('swap').onclick=()=>{
        if(working||!active()||!canSwap())return;
        const left=equipment.get('item_1');
        equipment.set('item_1',equipment.get('item_2'));equipment.set('item_2',left);
        gearRows();invalidate();
      };
      el('copy').onclick=()=>standalone(false);
      el('verify').onclick=()=>standalone(true);
      el('trial').onclick=()=>{
        const prior=confirmed;
        if(!prior?.copy||working)return;
        window.CTWTrialFrom({host,button:el('trial'),invoke,current:()=>active()&&confirmed===prior,
          origin:{kind:'resident',...identity,stamp,plan:prior.plan,revision:prior.revision,copy_revision:prior.copy.revision},
          copy:prior.copy.document.copy_sha256});
      };
    }else{
      el('apply').onclick=()=>{
        if(working||confirming||!canApply(confirmed))return;
        confirming=confirmed;
        const count=confirmed.changes.length;
        el('confirm').textContent='确认应用 '+count+' 项';
        showDifferences();
        const stock=confirmed.rehearsal.stock.filter(s=>s.available!==s.remaining);
        status('将应用到「'+name+'」'+(stock.length?'，同步调整库存 '+stock.length+' 种':'，库存不变')+'。确认前可查看变更或取消。');
        controls();
      };
      el('cancel').onclick=()=>{
        if(!confirming||working)return;
        confirming=null;status('已取消，未改动居民。');controls();
      };
      el('confirm').onclick=()=>task(async()=>{
        const prior=confirming;
        if(!prior||prior!==confirmed||!canApply(prior))throw Error('居民或方案已变化，请重新核对。');
        const count=prior.changes.length;
        confirming=confirmed=null;
        controls();
        status('正在核对本局居民、技能与库存…');
        let r;
        try{
          r=await invoke('apply_resident_plan',{key:prior.apply_key,pid,name_key,revision:prior.revision,count});
        }finally{
          if(active())clearFrame();
          onApplied();
        }
        if(!active())return;
        if(!r?.ok){
          const recovery=r?.restored===true?'已逐项回读并恢复先前变更。':
            r?.executed===false?'未提交变更。':'执行结果待确认，请重新读取，勿直接重试。';
          throw Error((r?.error||'本局方案未确认')+'。'+recovery);
        }
        const steps=prior.plan.skills.length+Number(!!prior.plan.equipment.length)+
          Number(prior.rehearsal.stock.some(s=>s.remaining!==s.available));
        if(r.executed!==true||r.key!==prior.apply_key||r.name_key!==name_key||r.pid!==pid||
          r.revision!==prior.revision||r.changed!==count||r.verified!==steps||r.attempted!==steps||r.restored!==false)
          throw Error('回读与本次方案不符，请重新读取，勿直接重试。');
        status('已应用并回读 '+count+' 项。技能、装备与相关库存均已核对。可重新读取最新数据。');
      });
      el('transfer').onclick=()=>task(async()=>{
        const prior=confirmed;
        if(!prior?.changes.length)return;
        status('正在复查本局方案与所需装备…');
        const r=await invoke('prepare_resident_transfer',{name_key,stamp,plan:prior.plan,revision:prior.revision});
        if(!active()||confirmed!==prior)return;
        validate(r);
        if(r.stamp!==stamp||r.revision!==prior.revision||r.executed!==false||typeof r.document!=='string'||
          r.document.length>65536||r.path!=null)throw Error('本局方案已变化，请重新核对。');
        const doc=JSON.parse(r.document);
        if(doc?.format!=='ctw-resident-plan/1'||!hash(doc.sha256)||
          ['skills','equipment'].some(k=>JSON.stringify(doc.changes?.[k])!==JSON.stringify(prior.plan[k])))
          throw Error('带入的技能或装备目标与已核对项不符。');
        const common={invoke,escape,dialog,isCurrent,slotLabel};
        const choose=()=>window.CTWSaveBasics.chooseWorld({...common,title:'个人方案 · 选择目标存档',button:'选择存档居民',
          hint:'只带入已核对的 '+prior.changes.length+' 项目标。请手动选择世界和居民，库存按所选存档重新计算。',
          back:()=>window.CTWResidentPlan({...common,name_key,pid,name,draft:r.document,editable,onApplied}),
          submit:(slot,data)=>{
            if(!hash(data.sha256))throw Error('无法复核所选世界，请重选。');
            const source={profile:slot.profile,slot:slot.slot,file:data.file,sha256:data.sha256};
            window.CTWSavedResidents({...common,source,label:slotLabel(slot),
              transfer:{draft:r.document,count:prior.changes.length,choose}});
          }});
        choose();
      });
    }
    el('add').onclick=()=>{
      const id=el('choose').value;
      if(!id||skills.has(id)||!choices.has(id)||working)return;
      skills.set(id,'10');
      skillRows();invalidate();
      const input=host.querySelector('[data-rp-skill="'+CSS.escape(id)+'"]');
      input?.focus();input?.select();
    };
    el('changes').onclick=showDifferences;
    el('stock').onclick=showStock;
    el('observe').onclick=showObservation;
    el('reset').onclick=()=>restore();
    el('refresh').onclick=read;
    el('import').onclick=()=>el('file').click();
    el('file').onchange=()=>{const file=el('file').files[0];el('file').value='';if(file)review(file);};
    el('review').onclick=()=>review(null);
    el('export').onclick=()=>review(null,true);
    read().then(()=>{
      const proposal=disk?.draft||draft;
      if(proposal&&active()&&view)review(new Blob([proposal],{type:'application/json'}));
    });
  };
})();

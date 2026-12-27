// A disk draft belongs to one file digest. Runtime speed is session-only.
(() => {
  'use strict';
  const labels={gold:'金币',mana:'法力',maximum:'法力上限',time:'时刻',x:'横坐标 X',y:'纵坐标 Y',hp:'生命',satiety:'饱食',
    xp:'累计经验',level:'等级',additional_dwarfs:'额外人口',production:'生产率',hardening:'硬化',magic:'法力技能',education:'可教育性',
    pet_hp:'宠物生命',monster_hp:'怪物生命',animal_hp:'其他生物生命'};
  const skills=['production','hardening','magic','education'];
  const paired=k=>['xp','level'].includes(k);
  const targetOf=(k,a)=>k===a.field||a.field==='maximum'&&k==='mana'||paired(k)&&paired(a.field);
  const animal=k=>window.CTWSavedHealth.label(k);
  const personal=k=>['hp','satiety','x','y'].includes(k)||animal(k);
  const num=Number.isFinite;
  const validId=n=>Number.isSafeInteger(n)&&n>0&&n<4294967295;
  const text=v=>num(v)?String(+v.toFixed(4)):'—';
  const stamp=n=>n?new Date(n).toLocaleString('zh-CN',{hour12:false}):'';
  const fieldKey=(field,id)=>field+'/'+id;
  const key=e=>fieldKey(e.field,e.serial);
  const phase=v=>v<300?'白天':v<360?'黄昏':v<560?'夜晚':'黎明';
  const display=(field,v)=>v===null?'未确认':field==='time'?text(v)+' 秒':text(v);
  function valid(plan){
    if(!Object.hasOwn(plan,'basics'))return true;
    const rows=plan.basics;
    if(!Array.isArray(rows)||!rows.length||rows.length>16395)return false;
    const seen=new Set(),animals=new Set();
    for(const e of rows){
      if(!e||!Object.hasOwn(labels,e.field)||(personal(e.field)?!validId(e.serial):e.serial!==0)||
        ![e.before,e.after].every(n=>num(n)&&n>=0)||e.before===e.after||seen.has(key(e)))return false;
      if(e.field==='gold'){
        if(![e.before,e.after].every(n=>Number.isSafeInteger(n)&&n<=2000000000)||
          plan.inventory?.entries?.some(row=>row?.id?.toLowerCase()==='money'))return false;
      }else if(e.field==='additional_dwarfs'){
        if(![e.before,e.after].every(n=>Number.isSafeInteger(n)&&n>=0&&n<=9998))return false;
      }else if(paired(e.field)||skills.includes(e.field)){
        const cap=e.field==='level'?40:e.field==='xp'?2147483647:9999;
        if(![e.before,e.after].every(n=>Number.isSafeInteger(n)&&n<=(cap)&&n>=(e.field==='xp'?0:1)))return false;
      }else if(![e.before,e.after].every(n=>Math.fround(n)===n))return false;
      if(e.field==='maximum'&&![e.before,e.after].every(n=>n>0&&n<=1e8))return false;
      if(animal(e.field)){
        if(e.before<=0||e.before>1e6||e.after>1e6||animals.has(e.serial)||animals.size>=4096||
          (e.field==='pet_hp'?e.before>=e.after:e.after!==0))return false;
        animals.add(e.serial);
      }
      if(e.field==='time'&&Math.max(e.before,e.after)>=620||e.field==='satiety'&&Math.max(e.before,e.after)>10)return false;
      seen.add(key(e));
    }
    return true;
  }
  function compare(report,plan){
    if(!valid(plan))return false;
    const targets=(plan.basics||[]).filter(e=>e.field!=='gold'),rows=report.basics??[];
    return Array.isArray(rows)&&rows.length===targets.length&&rows.every((r,i)=>{
      const a=targets[i];
      if(!r||r.field!==a.field||r.serial!==a.serial||r.before!==a.before||r.expected!==a.after||
        (a.serial?typeof r.name!=='string':r.name!==null)||r.actual!==null&&!num(r.actual))return false;
      return r.status===(r.actual===null?3:r.actual===a.after?0:r.actual===a.before?1:2);
    });
  }
  function sameSource(a,b){
    return a&&b&&['file','sha256','slot','profile'].every(k=>a[k]===b[k]);
  }
  function check(r,source,plan,action,prior=null){
    if(!r?.ok)throw Error(r?.error||'读取基础数值失败');
    const next={...plan};
    if(!Array.isArray(r.changes)||!Array.isArray(r.people)||!Array.isArray(r.size)||r.size.length!==2||
       !r.size.every(validId)||r.read_only!==true||!sameSource(r.source,source))throw Error('响应与所选世界不符，请重新读取。');
    if(r.changes.length)next.basics=r.changes;else delete next.basics;
    if(!valid(next))throw Error('变更有重复或越界。金币与库存中的 money 只能保留一处。');
    const people=new Map(r.people.map(p=>[p.serial,p]));
    if(people.size!==r.people.length||r.people.some(p=>!validId(p.serial)||typeof p.name!=='string'||!num(p.x)||!num(p.y)||
       typeof p.can_move!=='boolean'||![p.hp,p.max_hp,p.satiety].every(v=>v===null||num(v))))throw Error('居民名单不完整或有重复。');
    const before=new Map((plan.basics||[]).map(e=>[key(e),e])),after=new Map(r.changes.map(e=>[key(e),e]));
    const group=!!action&&Object.hasOwn(action,'all');
    const animals=window.CTWSavedHealth.verify(r.animals,r.size,prior,group?action:null,before,after,r.result);
    for(const e of r.changes){
      const original=animal(e.field)?animals.get(e.serial)?.hp:e.serial?people.get(e.serial)?.[e.field]:r[e.field];
      if(original!==e.before)throw Error('存档原值已变化，请重新打开。');
    }
    let changed=0;
    for(const k of new Set([...before.keys(),...after.keys()])){
      const a=before.get(k),b=after.get(k);
      if(a?.after===b?.after&&a?.before===b?.before)continue;
      const e=a||b;
      if(!action||action.operation!=='clear'&&(!targetOf(e.field,action)||
        (!group&&action.operation!=='fill_all'&&action.serial!==e.serial)))throw Error('响应包含未选字段。');
      changed++;
    }
    const at=k=>after.get(fieldKey(k,0))?.after??r[k];
    if(at('mana')>at('maximum'))throw Error('法力超过副本上限。');
    const hasExtra=after.has(fieldKey('additional_dwarfs',0));
    if((hasExtra||r.changes.some(e=>paired(e.field)))&&(!Array.isArray(r.thresholds)||r.thresholds.length!==40||
       r.thresholds.filter(v=>v<=at('xp')).length!==at('level')))throw Error('等级与累计经验不符。');
    if(hasExtra&&(r.people_error||at('level')+at('additional_dwarfs')>9999))throw Error('人口目标或名单无法核对。');
    if(action?.field==='additional_dwarfs'&&action.operation==='population'&&
        (!Number.isSafeInteger(at('additional_dwarfs'))||at('level')+at('additional_dwarfs')!==action.value))
      throw Error('返回的额外人口与预计总人数不符。');
    if(action&&(!Array.isArray(r.result?.skipped)||r.result.changed!==changed))throw Error('变更数量与所选字段不一致。');
    return next;
  }

  function choose(options){
    return chooseWorld({...options,title:'基础副本 · 选择存档',button:'打开副本编辑',
      hint:'按磁盘上次保存的进度编辑。不会改变运行中的游戏。',
      submit:(slot,data)=>window.CTWSaveProject({...options,slot,data,basicsFirst:true})});
  }
  async function chooseWorld({invoke,slotLabel,dialog,isCurrent,title,button,hint,submit,back,backLabel='返回本局方案'}){
    dialog(title,`<section id="sb-choose"><label for="sb-source">槽位与世界文件</label>
      <select id="sb-source" disabled><option value="">正在读取…</option></select>
      <div class="help" role="status"></div>
      <button class="btn primary" disabled></button></section>`);
    const host=document.getElementById('sb-choose'),select=host.querySelector('select'),go=host.querySelector('button');
    const current=()=>host.isConnected&&isCurrent(),note=s=>host.querySelector('[role=status]').textContent=s;
    go.textContent=button;note(hint);
    if(back){
      const b=document.createElement('button');b.className='btn';b.id='sb-return';
      b.textContent=backLabel;b.onclick=()=>{if(current())back();};
      const line=document.createElement('div');line.className='sb-row';go.replaceWith(line);line.append(b,go);
    }
    try{
      const catalog=await invoke('get_save_manager_catalog');
      if(!current())return;
      if(!catalog?.ok||!Array.isArray(catalog.slots))throw Error(catalog?.error||'无法读取存档槽位。');
      const rows=catalog.slots.filter(s=>s.profile&&s.slot).flatMap(slot=>window.CTWSaveWorlds(slot).map(f=>({slot,f})))
        .sort((a,b)=>(b.f.modified_ms||b.slot.modified_ms||0)-(a.f.modified_ms||a.slot.modified_ms||0));
      select.replaceChildren(new Option('请选择世界文件',''));
      if(!rows.length)throw Error('没有可读的世界文件。');
      rows.forEach(({slot,f},i)=>{
        const opt=new Option([slotLabel(slot),f.name,stamp(f.modified_ms||slot.modified_ms)].filter(Boolean).join(' · '),i);
        opt.title=slot.profile;select.add(opt);
      });
      select.disabled=false;
      select.onchange=()=>{go.disabled=select.value==='';note(go.disabled?'请选择槽位和世界文件。':rows[Number(select.value)].slot.profile);};
      select.focus();
      go.onclick=async()=>{
        if(!current()||go.disabled||select.value==='')return;
        const {slot,f}=rows[Number(select.value)];
        go.disabled=select.disabled=true;note('正在核对磁盘中的世界…');
        try{
          const data=await invoke('get_offline_save_data',{slot:slot.slot,profile:slot.profile,file:f.name,include_zero:true});
          if(!current())return;
          if(!data?.ok||data.file!==f.name||data.slot!==slot.slot)throw Error(data?.error||'文件已变化，请重选。');
          await submit(slot,data,current);
        }catch(e){if(current()){note(String(e?.message||e));go.disabled=select.disabled=false;}}
      };
    }catch(e){if(current())note(String(e?.message||e));}
  }

  function panel({host,source,plan,invoke,escape,active,note,commit,lock}){
    const el=id=>host.querySelector('#sb-'+id);
    let data=null,selected=0,review=false,growth=false,vitals=false;
    const health=window.CTWSavedHealth.panel({host,escape,send:action=>request(action,true)});
    const help=host.parentElement.querySelector('#sp-basic-help'),baseHelp=help?.textContent;
    const val=(field,id=0)=>plan().basics?.find(e=>e.field===field&&e.serial===id)?.after??
      (id?data.people.find(p=>p.serial===id)?.[field]:data[field]);
    const button=(k,op,label,value='')=>`<button type="button" class="btn" data-sb="${k}" data-op="${op}" data-value="${value}">${label}</button>`;
    function reset(field,id){
      const changed=plan().basics?.some(e=>e.field===field&&e.serial===id);
      if(changed&&field==='mana'&&data.mana>val('maximum')){
        return '<button class="sb-reset" data-sb="maximum" data-op="reset" title="原法力高于当前上限，一并恢复法力与上限" aria-label="恢复法力与上限原值">↶</button>';
      }
      const what=paired(field)?'等级与经验':field==='maximum'?'法力与上限':labels[field];
      return changed?`<button class="sb-reset" data-sb="${field}" data-op="reset" title="恢复${what}原值" aria-label="恢复${what}原值">↶</button>`:'';
    }
    function summary(field,id=0){
      const v=val(field,id),e=plan().basics?.find(e=>e.field===field&&e.serial===id);
      const unit=field==='mana'?' / '+text(val('maximum')):field==='hp'?' / '+text(data.people.find(p=>p.serial===id)?.max_hp):
        field==='satiety'?' / 10':field==='time'&&num(v)&&data.cycle?' · '+phase(v):'';
      return `<div class="sb-stat"><span>${labels[field]}</span>${e?' <s>'+text(e.before)+'</s>':''}
        <b class="${e?'green':''}">${display(field,v)}${unit}</b>${reset(field,id)}</div>`;
    }
    function resource(field){
      const v=val(field),isGold=field==='gold',isTime=field==='time',enabled=num(v)&&(!isTime||data.cycle===620);
      const options=isTime?[]:[['set','设为'],['add','增减'],['percent',isGold?'当前的 %':'上限的 %'],...(isGold?[['multiply','乘以']]:[])];
      const tools=isGold?[['add','+100',100],['add','−100',-100],['multiply','翻倍',2]]:
        isTime?[['set','白天',0],['set','黄昏',300],['set','夜晚',360],['set','黎明',560]]:
        [['zero','清零'],['percent','50%',50],['fill','补满']];
      const hint=isGold?data.gold_error:data.world_error||'当前目录的昼夜周期未核对，保留原时刻。';
      return `<div class="sb-group">${summary(field)}${!enabled?' <small>'+escape(hint||'原值不可用')+'</small>':`
        <div class="sb-row">${options.length?`<select id="sb-${field}-op" aria-label="${labels[field]}操作">${options.map(([k,n])=>`<option value="${k}">${n}</option>`).join('')}</select>`:'<span>第 '+data.day+' 天</span>'}
        <input type="number" step="any" id="sb-${field}" aria-label="${labels[field]}目标" placeholder="${isTime?'0 至小于 620 秒':'输入数值'}">
        ${button(field,'input','暂存')}</div><div class="sb-row sb-quick">${tools.map(args=>button(field,...args)).join('')}</div>`}</div>`;
    }
    function progression(){
      const level=val('level'),xp=val('xp'),steps=data.thresholds,start=steps?.[level-1],next=steps?.[level];
      const input=(field,hint,ops='')=>`<div class="sb-row">${ops}<input id="sb-${field}" type="number" step="any"
        aria-label="${labels[field]}目标" placeholder="${hint}">${button(field,'input','暂存')}</div>`;
      const options=(field,list)=>`<select id="sb-${field}-op" aria-label="${labels[field]}操作">${list.map(([k,n])=>`<option value="${k}">${n}</option>`).join('')}</select>`;
      const cap=`<div class="sb-group">${summary('maximum')}${num(val('maximum'))?
        input('maximum','新上限',options('maximum',[['set','保留当前'],['sync','同步补满']]))+
        `<small>当前法力 ${text(val('mana'))} · 降低上限时自动截断，恢复上限会一并恢复法力。</small>`:escape(data.world_error||'原值不可用')}</div>`;
      const levels=`<div class="sb-group">${summary('level')}${num(start)?
        input('level','1 至 40',options('level',[['level','目标等级'],['add_levels','增减等级']]))+
        `<div class="sb-row sb-quick">${level>1?button('level','add_levels','降一级',-1):''}${button('xp','level_start','本级起点')}${num(next)?button('level','next','升一级'):''}</div>`:
        `<small>${escape(data.level_error||'本机标准等级表未核对，保留原值。')}</small>`}</div>`;
      const progress=num(start)?`<div class="sb-group">${summary('xp')}
        ${input('xp','输入目标值',options('xp',[['set','累计值'],...(num(next)?[['progress','本级 %']]:[])]))}
        <small>${num(next)?`本级 ${xp-start} / ${next-start} · ${((xp-start)*100/(next-start)).toFixed(1)}% · 可设 0–99%`:'已到可核对的最高等级，累计经验最多 2147483647。'}</small></div>`:'';
      const training=skills.map(k=>`<div class="sb-group">${summary(k)}${val(k)>=1&&val(k)<=9999?input(k,'1 至 9999'):'<small>超出可核对范围，保留原值。</small>'}</div>`).join('');
      return `<div class="sb-grid"><div>${cap}${levels}${progress}</div><div class="sb-person">${num(val('production'))?training:escape(data.skill_error||data.world_error||'未读到技能')}
        <small>只调整副本数值。升级奖励、科技研究、人口变化和技能加成需在游戏中核对。</small></div></div>`;
    }
    function resident(){
      const row=data.people.find(p=>p.serial===selected);
      if(!row)return `<p class="help">${escape(data.people_error||'本世界没有已登记的居民。')}</p>`;
      const line=field=>{
        const v=val(field,row.serial),coord=field==='x'||field==='y',available=num(v)&&(!coord||row.can_move);
        return `<div class="sb-group">${summary(field,row.serial)}
          ${available?`<div class="sb-row"><input type="number" step="any" id="sb-${field}" placeholder="${coord?'像素':'目标值'}" aria-label="${labels[field]}目标">
          ${button(field,'input','暂存')}${coord?'':button(field,'fill','补满')}</div>`:'<small>'+ (coord?'当前行动格与位置不同':'该项原值无法确认')+'</small>'}</div>`;
      };
      return `<select id="sb-person" aria-label="存档居民">${data.people.map(p=>`<option value="${p.serial}" ${p.serial===selected?'selected':''}>${escape(p.name)} #${p.serial} · 生命 ${text(val('hp',p.serial))} · 饱食 ${text(val('satiety',p.serial))}</option>`).join('')}</select>
        <div class="sb-pair">${line('x')}${line('y')}</div>
        <small>像素坐标 · 地图 ${data.size[0]} × ${data.size[1]} 格，每格 60 像素。未检查落脚点。</small>
        ${line('hp')}${line('satiety')}
        <div class="sb-row sb-quick">${button('hp','fill_all','全体回血')}${button('satiety','fill_all','全体补饱食')}</div>`;
    }
    function render(){
      if(!data||host.hidden)return;
      const edits=plan().basics||[];
      if(!edits.length)review=false;
      const showHealth=!review&&vitals&&!!data.animals;
      if(help)help.textContent=showHealth?'只改独立副本的生命值。宠物不会降血。整类包含筛选外记录。未知、图外和已归零项保留。游戏读档效果待验。':baseHelp;
      const actor=e=>animal(e.field)?data.animals?.rows.find(p=>p.serial===e.serial)?.name||labels[e.field]:data.people.find(p=>p.serial===e.serial)?.name||'居民';
      const show=review?`<div class="sp-scroll"><table class="v2-table"><thead><tr><th>对象</th><th>项目</th><th>原值</th><th>副本</th><th>恢复</th></tr></thead>
        <tbody>${edits.map(e=>`<tr><td>${e.serial?escape(actor(e))+' #'+e.serial:'世界'}</td><td>${labels[e.field]}</td>
        <td>${display(e.field,e.before)}</td><td class="green">${display(e.field,e.after)}</td><td><button class="btn" data-sb="${e.field}" data-op="reset" data-person="${e.serial}">${paired(e.field)||e.field==='maximum'?'成组恢复':'恢复'}</button></td></tr>`).join('')}</tbody></table></div>`:showHealth?'<div id="sv-panel"></div>':growth?progression():
        `<div class="sb-grid"><div>${['gold','mana','time'].map(resource).join('')}</div><div class="sb-person">${resident()}</div></div>`;
      host.innerHTML=`<div class="sb-row sb-top"><strong>存档数值 · ${data.people.length} 名居民</strong>
        ${review?'':`<button class="btn soft" id="sb-animals">${showHealth?'日常与居民':'宠物与生物'}</button>
          <button class="btn soft" id="sb-growth">${growth&&!showHealth?'日常与居民':'成长与技能'}</button>`}
        ${edits.length?`<button class="btn soft" id="sb-list">${review?'返回编辑':'查看 '+edits.length+' 项变更'}</button>${button('gold','clear','全部恢复')}`:''}</div>${show}`;
      if(el('person'))el('person').onchange=()=>{selected=Number(el('person').value);render();};
      if(el('list'))el('list').onclick=()=>{review=!review;render();};
      if(el('growth'))el('growth').onclick=()=>{growth=showHealth||!growth;vitals=false;health.reset();render();};
      if(el('animals'))el('animals').onclick=()=>{
        if(showHealth){growth=vitals=false;health.reset();render();}
        else request(null,true);
      };
      if(showHealth)health.render(data.animals,edits);
    }
    async function request(action=null,withHealth=false){
      if(!active())return;
      const previous=plan();
      lock(true);note(action?'正在核对目标值…':'正在读取存档数值和居民…');
      try{
        const r=await invoke(withHealth?'plan_saved_health':'plan_save_basics',{source,changes:previous.basics||[],action});
        if(!active()||previous!==plan())return;
        const next=check(r,source,previous,action,data?.animals);
        if(withHealth&&!r.animals)throw Error('缺少存档生物名单。');
        if(withHealth){vitals=true;growth=false;health.reset();}
        if(!r.animals&&data?.animals)r.animals=data.animals;
        data=r;
        if(!selected)selected=data.people[0]?.serial||0;
        if(action){
          const {changed,skipped,unchanged}=r.result;
          if(changed)commit(next);
          note((changed?'草稿已更新 '+changed+' 项，可撤销。':'目标与原值相同，草稿未变。')+
            (unchanged?' 无需调整 '+unchanged+' 项。':'')+
            (skipped.length?' 跳过 '+skipped.length+' 项 · '+skipped.slice(0,3).map(v=>'#'+v.serial+' '+v.reason).join('，')+(skipped.length>3?'…':''):''),!!skipped.length);
        }else note('暂存后点“核对差异”，确认后可导出独立副本。');
        render();
      }catch(e){if(active())note(String(e?.message||e),true);}
      finally{lock(false);}
    }
    host.onclick=e=>{
      const b=e.target.closest('[data-sb]');
      if(!b||b.disabled||!active())return;
      const field=b.dataset.sb;
      let operation=b.dataset.op,value=b.dataset.value?Number(b.dataset.value):null;
      const serial=operation==='fill_all'||!personal(field)?0:Number(b.dataset.person||selected);
      if(operation==='input'){
        const input=el(field);
        operation=el(field+'-op')?.value||'set';
        value=input.valueAsNumber;
        if(!num(value)){note('请先填写'+labels[field]+'目标。',true);input.focus();return;}
      }
      request({field,serial,operation,value});
    };
    host.onkeydown=e=>{
      if(e.key==='Enter'&&e.target.matches('input[type=number]')){
        e.preventDefault();e.target.closest('.sb-row')?.querySelector('[data-op=input]')?.click();
      }
    };
    function controls(){
      health.controls();
    }
    return {open:(withHealth=false)=>{if(data)render();else request(null,withHealth);},render,controls};
  }
  window.CTWSaveBasics={valid,compare,panel,choose,chooseWorld,labels,display};
})();

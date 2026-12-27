// A live report is requested explicitly. The disk view reuses the exact
// bytes already checked for the selected world and its paired backup.
(() => {
  'use strict';
  // Editable sessions expose the build separately from the legacy read flag.
  function reportBuild(connection){
    const id=connection?.build ?? connection?.read_only_build;
    return [27408575,27501645,27594712].includes(id) ? id : null;
  }
  const labels={
    has_pandora_chest:'潘多拉宝箱',has_pandora_event:'潘多拉事件',pandora_shop_ratio:'潘多拉商店倍率',
    has_merchant_shop:'商人商店',bloodmoon_active:'血月活动',ent_level:'树人等级',
    global_warming:'全球变暖',plant_growth_ratio:'植物生长倍率',sudden_climate:'气候突变',
    additional_dwarfs:'额外矮人',monsters_wave_sound_play:'波次音效',mining_ratio:'挖掘倍率',
    dwarfs_dies_into_monsters_wave:'矮人与波次关联值（含义待核对）',goblins_camp_kill_count:'哥布林营地击败计数',
    goblins_camp_attack_count:'哥布林营地进攻计数',pirate_ship_level:'海盗船等级',totem_colony_level:'图腾聚落等级',
    ww_boss_killing_amount:'首领击败记录',library_craft:'图书馆 · 生产率',library_healt:'图书馆 · 硬化',
    library_mana:'图书馆 · 法力',library_skill:'图书馆 · 可教育性'
  };
  const names={unset:'未赋值',boolean:'开关',integer:'整数',float:'小数',unsupported:'未解析'};
  const valid=e=>e&&({
    unset:!Object.hasOwn(e,'value'),boolean:typeof e.value==='boolean',
    integer:Number.isInteger(e.value)&&e.value>=-2147483648&&e.value<=2147483647,
    float:Number.isFinite(e.value)&&Number.isFinite(Math.fround(e.value)),
    unsupported:Number.isSafeInteger(e.value)&&e.value>=4&&e.value<=4294967295
  })[e.kind]===true;
  const show=e=>!e?'无记录':e.kind==='unset'?'未赋值':e.kind==='unsupported'?'未解析':
    e.kind==='boolean'?(e.value?'是':'否'):String(e.value);
  const titleFor=key=>Object.hasOwn(labels,key)?labels[key]:'其他字段';
  const validKey=key=>typeof key==='string'&&/^[A-Za-z0-9_.:/-]{1,128}$/.test(key);
  const typed=e=>e?.kind==='unsupported'?'未解析 · 类型 '+e.value:
    !e||e.kind==='unset'?show(e):names[e.kind]+' · '+show(e);
  function validDelta(d){
    if(!d?.ok)return d?.ok===false&&typeof d.error==='string'&&!!d.error;
    if(d.ok!==true||![d.before,d.after,d.unresolved].every(n=>Number.isInteger(n)&&n>=0&&n<=1024)||
        !Array.isArray(d.changes)||d.changes.length>d.before+d.after)return false;
    const seen=new Set();
    let before=d.before,after=d.after;
    for(const r of d.changes){
      if(!validKey(r?.key)||seen.has(r.key)||![r.before,r.after].every(e=>e===null||valid(e))||
        (r.before?.kind===r.after?.kind&&r.before?.value===r.after?.value))return false;
      seen.add(r.key);
      if(r.before)before--;
      if(r.after)after--;
    }
    return before===after&&before>=d.unresolved;
  }
  window.CTWFieldDelta=Object.freeze({valid:validDelta,title:titleFor,typed,reportBuild});
  function index(data){
    if(!data?.ok)throw Error(data?.error||'没有可用的世界事件记录');
    if(!Array.isArray(data.rows)||data.count!==data.rows.length||data.count>1024||
      !data.rows.every(r=>validKey(r?.key)&&valid(r.entry))||
      new Set(data.rows.map(r=>r.key)).size!==data.count||
      !['unset','unsupported'].every(k=>data[k]===data.rows.filter(r=>r.entry.kind===k).length))
      throw Error('世界字段和计数不一致，请重新读取。');
    if ((Object.hasOwn(data,'changed_count')||data.rows.some(r=>Object.hasOwn(r,'is_changed'))) &&
        (data.rows.some(r=>typeof r.is_changed!=='boolean') ||
         data.changed_count!==data.rows.filter(r=>r.is_changed).length))
      throw Error('本局事件变更标记与计数不一致，请刷新。');
    return new Map(data.rows.map(r=>[r.key,r.entry]));
  }
  const markup=live=>`<div class="wf-bar"><strong id="wf-source"></strong>${live?'<button class="btn soft" id="wf-refresh">刷新本局</button>':''}</div>
    <div id="wf-status" role="status"></div>
    <div id="wf-view" hidden>
      <div class="wf-bar"><div class="segmented"><button data-wf-group="all">全部</button>
        <button data-wf-group="value">有值</button><button data-wf-group="unset">未赋值</button>
        ${live?'':'<button data-wf-group="changed">与备份不同</button>'}</div>
        <input type="search" id="wf-search" aria-label="搜索世界事件" placeholder="搜索名称或字段名">
        <span id="wf-count" class="help"></span></div>
      <div id="wf-rows"></div>
      <div class="help">图书馆字段单独记录，技能等级请查看矮人档案。事件计数的起止时间尚未核对。</div>
    </div>`;
  function mount(host,escape,live){
    host.innerHTML=markup(live);
    const el=k=>host.querySelector('#wf-'+k), buttons=[...host.querySelectorAll('[data-wf-group]')];
    let mode='all',rows=[];
    function reset(source,msg,bad=false){
      el('view').hidden=true;el('rows').replaceChildren();el('search').value='';rows=[];mode='all';
      el('source').textContent=source;el('status').textContent=msg;el('status').classList.toggle('gold',bad);
    }
    function render(){
      const terms=el('search').value.trim().toLowerCase().split(/\s+/);
      const subset=rows.filter(r=>mode==='all'?r.now:mode==='changed'?r.changed:mode==='unset'?
        r.now?.kind==='unset':r.now&&!['unset','unsupported'].includes(r.now.kind));
      const visible=subset.filter(r=>terms.every(s=>r.match.includes(s)));
      for(const b of buttons){
        b.classList.toggle('active',b.dataset.wfGroup===mode);
        b.setAttribute('aria-pressed',String(b.dataset.wfGroup===mode));
      }
      el('count').textContent=visible.length+' / '+subset.length;
      el('rows').innerHTML=visible.map(({key,title,now,old,changed,flagged})=>
        `<div class="wf-row" data-wf-key="${escape(key)}">
          <div><b>${escape(title)}</b>${flagged?'<span class="tag gold" data-wf-native title="来自游戏当前的变更标记，不代表与存档副本存在差异">本局变更</span>':''}<small>${escape(key)}</small></div>
          <span class="help">${escape(!now||now.kind==='unset'?'':now.kind==='unsupported'?'类型 '+now.value:names[now.kind])}</span>
          <strong>${changed?'<small>备份 '+escape(show(old))+' → </small>':''}${escape(show(now))}</strong></div>`
      ).join('')||'<p class="help">'+(mode==='changed'&&!subset.length?'与备份相比未发现可确认的变化。':'没有匹配的事件字段。')+'</p>';
      el('rows').scrollTop=0;
    }
    function load(source,fields,backup){
      reset(source,'');
      const current=index(fields);
      let prior;
      if(!live){
        const b=host.querySelector('[data-wf-group="changed"]');
        try{prior=index(backup);b.title='';}catch(e){b.title=String(e.message||e);}
        b.disabled=!prior;
      }
      const flags=new Set(live?fields.rows.filter(r=>r.is_changed).map(r=>r.key):[]);
      const keys=new Set([...current.keys(),...(prior?.keys()||[])]);
      rows=[...keys].map(key=>{
        const now=current.get(key),old=prior?.get(key);
        const title=titleFor(key);
        const changed=!!prior&&(old?.kind!==now?.kind||old?.value!==now?.value);
        return {key,now,old,changed,title,flagged:flags.has(key),
          match:[key,title,names[now?.kind],show(now),changed?show(old):'',flags.has(key)?'本局变更':''].join(' ').toLowerCase()};
      }).sort((a,b)=>Number(b.changed)-Number(a.changed)||Number(a.now?.kind==='unset')-Number(b.now?.kind==='unset'));
      el('status').textContent=`共 ${fields.count} 项 · 未赋值 ${fields.unset} 项`+(fields.unsupported?' · 未解析 '+fields.unsupported+' 项':'')+
        (live?(Number.isInteger(fields.changed_count)?' · 游戏标记变更 '+flags.size+' 项':''):prior?' · 与备份不同 '+rows.filter(r=>r.changed).length+' 项':' · 没有可核对的备份记录');
      el('view').hidden=false;
      render();
    }
    for(const b of buttons)b.onclick=()=>{mode=b.dataset.wfGroup;el('search').value='';render();};
    el('search').oninput=render;
    return {el,reset,load};
  }
  window.CTWDiskFields=(host,escape,data)=>{
    const view=mount(host,escape,false),source=data.slot+' · '+data.file+' · 存档事件';
    try{view.load(source,data.fields,data.backup?.ok?data.backup.fields:null);}
    catch(e){view.reset(source,String(e.message||e),true);}
  };
  window.CTWLiveFields=({dialog,escape,invoke,connection,isCurrent})=>{
    dialog('本局世界记录','<section id="world-fields"></section>');
    const host=document.getElementById('world-fields'),view=mount(host,escape,true);
    const button=view.el('refresh');
    const active=()=>host.isConnected&&isCurrent();
    async function read(){
      if(button.disabled||!active())return;
      button.disabled=true;view.reset('当前世界 · 只读','正在读取世界事件…');
      try{
        const initial=connection();
        if(!initial.connected||!initial.pid)throw Error('未连接游戏，请先进入存档世界。');
        const data=await invoke('get_live_world_fields',{});
        if(!active())return;
        if(!data?.ok)throw Error(data?.error||'未读取到本局世界记录');
        const now=connection();
        if(!now.connected||data.pid!==initial.pid||data.pid!==now.pid||!reportBuild(initial)||
           data.build!==reportBuild(now)||data.build!==reportBuild(initial)||data.live!==true||data.read_only!==true||
           ![data.width,data.height].every(v=>Number.isInteger(v)&&v>0&&v<=1000)||
           typeof data.signature!=='string'||data.signature.split(':')[1]!==data.width+'x'+data.height||
           !Number.isSafeInteger(data.captured_ms)||data.captured_ms<=0)
          throw Error('本局来源、版本或地图不一致，请刷新连接。');
        view.load('当前世界 '+data.width+' × '+data.height+' · '+new Date(data.captured_ms).toLocaleTimeString()+' 读取',data.fields);
      }catch(e){if(active())view.reset('当前世界 · 只读',String(e.message||e),true);}
      finally{if(active())button.disabled=false;}
    }
    button.onclick=read;read();
  };
})();

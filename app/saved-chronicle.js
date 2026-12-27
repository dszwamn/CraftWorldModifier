// Read-only history. Keep the file ordinal even when matching rows repeat.
// The common prefix also compares opaque icon IDs, available only in Rust.
(() => {
  'use strict';
  const PAGE=50;
  const hash=s=>typeof s==='string'&&/^[0-9a-f]{64}$/.test(s);
  const uint=v=>Number.isSafeInteger(v)&&v>=0&&v<=4294967295;
  const typeKey=r=>Number(r.standard)+':'+r.id;
  const nameKey=r=>Number(r.female)+':'+(r.name_index??r.index);
  const kinds={waves:'怪物波次',people:'居民与英雄',pandora:'潘多拉目录',other:'其他事件'};
  const sameWorld=(a,b)=>a&&b&&['profile','slot','file','size','modified_ms'].every(k=>a[k]===b[k]);
  function verify(r,world){
    const fail=()=>{throw Error('文件、事件顺序或对照信息不一致，请刷新槽位。');};
    if(!r?.ok)throw Error(r?.error||'未能读取事件记录。');
    if(r.read_only!==true||r.live!==false||r.same_world_confirmed!==false||!sameWorld(r.source,world)||
       !hash(r.source.sha256)||r.current?.sha256!==r.source.sha256||!Array.isArray(r.types)||!Array.isArray(r.names))fail();
    const types=new Map(),names=new Map();
    for(const t of r.types){
      if(!t||typeof t.id!=='string'||!t.id||typeof t.standard!=='boolean'||typeof t.title!=='string'||
        !Object.hasOwn(kinds,t.group)||!Array.isArray(t.keys)||!t.keys.every(k=>typeof k==='string'&&k)||
        types.has(typeKey(t))||(t.group==='pandora')!==(t.keys.length>0)||t.standard&&t.keys.length)fail();
      types.set(typeKey(t),t);
    }
    for(const n of r.names){
      if(!n||!uint(n.index)||n.index>=4096||typeof n.female!=='boolean'||names.has(nameKey(n))||
        n.name!==null&&typeof n.name!=='string')fail();
      names.set(nameKey(n),n);
    }
    const validateLog=log=>{
      if(!log||!hash(log.sha256)||!uint(log.day)||!Array.isArray(log.rows)||log.rows.length>65536||
        !(log.residents===null&&log.roster_matches===null||uint(log.residents)&&typeof log.roster_matches==='boolean'))fail();
      let day=1;
      for(const e of log.rows){
        if(!e||typeof e.standard!=='boolean'||typeof e.id!=='string'||!types.has(typeKey(e))||
           !uint(e.day)||e.day<day||e.day>log.day||!uint(e.variant)||e.variant>4096||e.standard&&e.variant!==0||
           !(e.name_index===null&&e.female===null||uint(e.name_index)&&typeof e.female==='boolean'&&names.has(nameKey(e))))fail();
        day=e.day;
      }
    };
    validateLog(r.current);
    if(r.backup===null){
      if(r.common!==null||typeof r.reason!=='string'||!r.reason)fail();
    }else{
      validateLog(r.backup);
      if(r.reason!==null||!uint(r.common)||r.common>Math.min(r.current.rows.length,r.backup.rows.length))fail();
      for(let i=0;i<r.common;i++){
        if(!['id','day','variant','standard','name_index','female'].every(k=>r.current.rows[i][k]===r.backup.rows[i][k]))fail();
      }
    }
    return {...r,types,names};
  }

  window.CTWSavedChronicle=({slot,slotLabel,dialog,invoke,escape,isCurrent,back})=>{
    dialog('存档事件记录',`<section id="saved-chronicle">
      <div class="sc-tools">
        <select id="sc-world" aria-label="选择存档与世界" disabled></select>
        <button class="btn soft" id="sc-read" disabled>读取事件</button>
        <button class="btn" id="sc-refresh">刷新槽位</button>
        ${back?'<button class="btn" id="sc-back">返回定义</button>':''}
      </div>
      <div id="sc-status" role="status"></div>
      <div id="sc-body" hidden>
        <div class="sc-tools">
          <select id="sc-view" aria-label="记录范围">
            <option value="current">当前存档</option><option value="backup">同名备份</option>
            <option value="changes">分歧后的记录</option>
          </select>
          <select id="sc-kind" aria-label="事件分类"><option value="">全部事件</option>
            ${Object.entries(kinds).map(([k,v])=>`<option value="${k}">${v}</option>`).join('')}
          </select>
          <input id="sc-find" type="search" aria-label="查找事件" placeholder="搜索名称、事件 ID、第几天或 #序号">
          <button class="btn" id="sc-order">最新在前</button>
        </div>
        <div class="help" id="sc-note"></div>
        <div id="sc-list" tabindex="0" role="list" aria-label="事件明细"></div>
        <div class="sc-tools"><span id="sc-count" role="status"></span>
          <button class="btn" id="sc-prev">上一页</button><button class="btn" id="sc-next">下一页</button>
        </div>
      </div>
      <div class="help">按文件顺序对照。备份未必更早，姓名编号和日志相同也无法确认身份。波次记录不代表本局倒计时。</div>
    </section>`);
    const host=document.getElementById('saved-chronicle'),el=k=>host.querySelector('#sc-'+k);
    const active=()=>host.isConnected&&isCurrent(),selected=()=>worlds[Number(el('world').value)-1];
    let worlds=[],report=null,page=0,filtered=[],latest=true,serial=0,busy=false;
    const status=(s,warn=false)=>{el('status').textContent=s;el('status').classList.toggle('gold',warn);};
    function reset(){
      report=null;page=0;latest=true;filtered=[];el('body').hidden=true;el('list').replaceChildren();
      el('view').value='current';el('kind').value='';el('find').value='';el('status').title='';
      el('note').textContent=el('count').textContent='';
    }
    function controls(){
      el('world').disabled=busy||!worlds.length;el('read').disabled=busy||!selected();
      el('refresh').disabled=busy;
    }
    function paint(){
      const from=page*PAGE,max=Math.ceil(filtered.length/PAGE);
      el('list').innerHTML=filtered.slice(from,from+PAGE).map(({event:e,index,source,person,type:t})=>{
        const keys=t.keys.length>1?' · 同名候选 '+t.keys.join('、'):'';
        const code=e.id+(e.standard?'':' · 变体 '+e.variant)+keys;
        return `<div role="listitem" class="sc-entry" data-sc-row="${index}">
          <span>第 ${e.day} 天<small>${source} #${index}</small></span>
          <div><b>${escape(t.title)}</b><small>${escape(code)}</small></div>
          <span>${escape(person||kinds[t.group])}</span></div>`;
      }).join('')||'<p class="help">所选范围没有匹配的事件。</p>';
      el('list').scrollTop=0;
      el('count').textContent='共 '+filtered.length+' 条'+(max?' · 第 '+(page+1)+' / '+max+' 页':'');
      el('prev').disabled=page===0;el('next').disabled=page+1>=max;
      el('order').textContent=latest?'最新在前':'最早在前';
    }
    function render(){
      if(!report||!active())return;
      page=0;filtered=[];
      const {current,backup,common,names,types}=report,view=el('view').value;
      const query=el('find').value.trim().toLowerCase(),kind=el('kind').value;
      const roster=log=>log.residents===null?'居民名单未核对':
        '居民 '+log.residents+' 人 · 姓名与性别收支'+(log.roster_matches?'吻合':'有差异');
      const add=(log,source,start)=>{
        for(let k=start;k<log.rows.length;k++){
          const event=log.rows[k],index=k+1,type=types.get(typeKey(event));
          if(kind&&type.group!==kind)continue;
          const n=event.name_index===null?null:names.get(nameKey(event));
          const person=n?((n.name||'未知姓名')+' · '+(n.female?'女':'男')+' #'+n.index):'';
          if(query&&(/^#\d+$/.test(query)?index!==Number(query.slice(1)):
            ![person,event.id,type.title,kinds[type.group],...type.keys,'第 '+event.day+' 天','第'+event.day+'天',source]
              .join(' ').toLowerCase().includes(query)))continue;
          filtered.push({event,index,source,person,type});
        }
      };
      if(view==='changes'){
        add(current,'当前',common);add(backup,'备份',common);
        filtered.sort((a,b)=>a.event.day-b.event.day||a.index-b.index);
        el('note').textContent='开头连续相同 '+common+' 条 · 此后当前 '+(current.rows.length-common)+
          ' 条 · 备份 '+(backup.rows.length-common)+' 条。各自保留文件序号。';
      }else{
        const log=report[view];
        add(log,view==='current'?'当前':'备份',0);
        const waves=log.rows.filter(r=>types.get(typeKey(r)).group==='waves').length;
        el('note').textContent='第 '+log.day+' 天 · 波次 '+waves+' 条 · '+roster(log)+' · 摘要 '+log.sha256.slice(0,10);
      }
      if(latest)filtered.reverse();
      paint();
    }
    async function read(){
      const world=selected();
      if(!world||busy||!active())return;
      const n=++serial;busy=true;reset();controls();status('正在读取事件及同名备份…');
      try{
        const raw=await invoke('read_saved_chronicle',{world});
        if(!active()||serial!==n)return;
        report=verify(raw,world);
        const {backup,current,common,reason}=report;
        for(const opt of el('view').options)opt.disabled=opt.value!=='current'&&!backup;
        status('当前 '+current.rows.length+' 条'+(backup?' · 备份 '+backup.rows.length+' 条 · 开头连续相同 '+common+' 条':
          ' · 仅显示当前文件，备份未核对。'+reason),!backup);
        el('status').title=world.profile+' · '+current.sha256+(backup?'\n备份 '+backup.sha256:'');
        render();el('body').hidden=false;
      }catch(e){if(active()&&serial===n){reset();status(String(e?.message||e),true);}}
      finally{if(active()&&serial===n){busy=false;controls();}}
    }
    async function catalog(initial){
      if(!active()||busy)return;
      const prior=selected(),n=++serial;busy=true;reset();controls();worlds=[];status('正在读取槽位列表…');
      const select=el('world');select.replaceChildren(new Option('选择槽位及世界文件',''));
      try{
        const c=await invoke('get_save_manager_catalog');
        if(!active()||serial!==n)return;
        if(!c?.ok||!Array.isArray(c.slots))throw Error(c?.error||'无法读取槽位。');
        for(const s of c.slots){
          for(const f of window.CTWSaveWorlds(s)){
            const world={profile:s.profile,slot:s.slot,file:f.name,size:f.size,modified_ms:f.modified_ms};
            if(!s.profile||!s.slot||!Number.isSafeInteger(f.size)||f.size<8||!Number.isSafeInteger(f.modified_ms))continue;
            const opt=new Option(slotLabel(s)+' · '+f.name+' · '+new Date(f.modified_ms).toLocaleString(),String(worlds.push(world)));
            opt.title=s.profile;select.add(opt);
            if(initial&&slot&&s.slot===slot.slot&&s.profile===slot.profile&&!select.value||
              prior&&s.slot===prior.slot&&s.profile===prior.profile&&prior.file===f.name)select.value=opt.value;
          }
        }
        status(worlds.length?'选择世界后点“读取事件”。':'未发现可读取的世界文件。');
      }catch(e){if(active()&&serial===n)status(String(e?.message||e),true);}
      finally{if(active()&&serial===n){busy=false;controls();}}
    }
    if(back)el('back').onclick=()=>{if(active())back();};
    el('world').onchange=()=>{serial++;busy=false;reset();controls();status('世界文件已切换，请重新读取。');};
    el('view').onchange=el('kind').onchange=el('find').oninput=render;
    el('prev').onclick=()=>{if(page){page--;paint();}};
    el('next').onclick=()=>{if((page+1)*PAGE<filtered.length){page++;paint();}};
    el('order').onclick=()=>{latest=!latest;render();};
    el('read').onclick=read;el('refresh').onclick=()=>catalog(false);
    catalog(true);
  };
})();

// The user explicitly selects a file or asks to scan the listed slots.
// No inference about a live world or the order of files across cloud profiles.
(() => {
  'use strict';
  const hash=s=>typeof s==='string'&&/^[a-f0-9]{64}$/.test(s);
  const near=(a,b)=>Number.isFinite(a)&&Math.abs(a-b)<1e-7;
  const seconds=n=>n>0&&n<.001?'<0.001 秒':Number(n.toFixed(3))+' 秒';
  function observed(r){
    return r&&typeof r.spawner==='boolean'&&Number.isSafeInteger(r.day)&&r.day>=0&&r.day<=100000000&&
      [r.chest_flag,r.event_flag].every(v=>v===null||typeof v==='boolean')&&
      Number.isFinite(r.elapsed)&&r.elapsed>=0&&Array.isArray(r.chests)&&r.chests.length<=20000&&
      new Set(r.chests.map(o=>o.serial)).size===r.chests.length&&r.chests.every(o=>o.id==='pandora_chest'&&o.on_map===true&&
        [o.col,o.row,o.serial].every(n=>Number.isSafeInteger(n)&&n>=0)&&o.serial>0&&o.serial<0xffffffff);
  }
  function valid(r,source){
    if(!r?.ok||r.live!==false||r.read_only!==true||r.applied!==false||r.lock_active!==false||r.same_world_confirmed!==false||
       r.actual_timer!==null||r.simulation!==null||r.file!==source.file||!hash(r.source_sha256)||!observed(r.current)||
       !(r.cycle===null||r.cycle===620))return false;
    const a=r.backup,b=r.current;
    if(a===null?r.backup_sha256!==null:!hash(r.backup_sha256)||!observed(a))return false;
    if(r.source_sha256===r.backup_sha256&&JSON.stringify(a)!==JSON.stringify(b))return false;
    if(r.gap===null)return r.history_added===null&&typeof r.reason==='string'&&!!r.reason;
    if(!a||!r.cycle||![a,b].every(o=>o.spawner&&o.elapsed<r.cycle&&!o.chests.length&&o.chest_flag===false&&o.event_flag===false)
      ||!Number.isSafeInteger(r.history_added)||r.history_added<0||r.history_added>65536)return false;
    const delta=(b.day-a.day)*r.cycle+b.elapsed-a.elapsed;
    return delta>0&&near(r.gap,delta)&&r.reason===null;
  }

  window.CTWPandoraSaves=async({dialog,escape,invoke,slotLabel})=>{
    dialog('潘多拉 · 存档对照',`<section id="pandora-saves">
      <div class="ps-tools"><select id="ps-world" aria-label="选择存档世界" disabled><option value="">选择槽位与世界</option></select>
        <button class="btn" id="ps-read" disabled>核对所选</button>
        <button class="btn soft" id="ps-find" disabled>核对全部</button><button class="btn" id="ps-stop" hidden>停止核对</button></div>
      <div id="ps-pane"><table class="v2-table"><thead><tr><th>槽位与世界</th><th>同名备份</th><th>当前存档</th><th>世界时钟差</th></tr></thead>
        <tbody id="ps-rows"></tbody></table></div>
      <div class="ps-tools"><span id="ps-summary" class="help"></span></div>
      <div id="ps-status" role="status">正在读取槽位列表…</div>
      <p class="help">世界时钟差仅反映两份文件的读数差异，无法据此确认潘多拉的剩余时间、存档先后或世界身份。</p>
    </section>`);
    const host=document.getElementById('pandora-saves'),el=k=>host.querySelector('#ps-'+k);
    const worlds=[];
    let busy=true,stop=false;
    const say=(s,warn=false)=>{el('status').textContent=s;el('status').classList.toggle('gold',warn);};
    function controls(){
      el('world').disabled=el('find').disabled=busy||!worlds.length;
      el('read').disabled=busy||!el('world').value;
    }
    const flags=a=>a.chest_flag===null||a.event_flag===null?'标记未确认':
      a.chest_flag!==!!a.chests.length?'盒子标记不符':a.event_flag?'事件开启':'事件关闭';
    const display=a=>!a?'—':(a.spawner?'生成器已识别':'未确认生成器')+' · '+a.chests.length+' 盒'+
      '<small>'+flags(a)+'</small>'+
      '<small>第 '+a.day+' 天 · '+escape(seconds(a.elapsed))+'</small>'+
      (a.chests.length?'<small>'+a.chests.slice(0,6).map(c=>'#'+c.serial+' ('+c.col+', '+c.row+')').join('、')+'</small>':'');
    function append(i,r,error){
      const {source,name}=worlds[i],tr=document.createElement('tr');
      tr.innerHTML='<td title="'+escape(source.profile)+'">'+escape(name)+'</td>';
      if(!r)tr.innerHTML+='<td colspan="3">'+escape(error)+'</td>';
      else{
        tr.innerHTML+='<td title="'+(r.backup_sha256||'')+'">'+display(r.backup)+'</td><td title="'+r.source_sha256+'">'+display(r.current)+'</td>'+
          '<td>'+(r.gap==null?escape(r.reason):escape(seconds(r.gap))+'<small>日志新增 '+r.history_added+' 条</small>')+'</td>';
      }
      el('rows').append(tr);
    }
    async function read(all){
      if(busy||!all&&!el('world').value)return;
      const ids=all?worlds.map((_,i)=>i):[Number(el('world').value)];
      const unique=new Set();
      let checked=0,usable=0,events=0;
      busy=true;stop=false;el('rows').replaceChildren();el('summary').textContent='';
      el('stop').hidden=!all;el('stop').disabled=false;controls();
      for(const i of ids){
        if(!host.isConnected||stop)break;
        const {source,name}=worlds[i];
        say('正在核对 '+name+' · '+(el('rows').childElementCount+1)+' / '+ids.length);
        try{
          const r=await invoke('compare_saved_pandora',{source,target:null,backup_sha256:null});
          if(!host.isConnected)return;
          if(!valid(r,source))throw Error(r?.error||'存档与时钟记录不一致');
          append(i,r);
          checked++;
          if(r.gap!=null){usable++;unique.add(r.source_sha256+'|'+r.backup_sha256);}
          if(r.backup&&(r.current.event_flag||r.backup.event_flag))events++;
          el('summary').textContent='可对照时钟差 '+usable+' 对 · 去重后 '+unique.size+' 对 · 事件开启 '+events+' 对';
        }catch(e){if(!host.isConnected)return;append(i,null,String(e?.message||e));}
      }
      busy=false;el('stop').hidden=true;
      controls();
      const failed=el('rows').childElementCount-checked;
      say((stop?'已停止。':'核对完成。')+'读取 '+checked+' 份世界文件'+(failed?'，另有 '+failed+' 份未通过核对。':'。'),failed>0);
    }
    el('world').onchange=()=>{controls();say('点“核对所选”读取当前文件。');};
    el('read').onclick=()=>read(false);
    el('find').onclick=()=>read(true);
    el('stop').onclick=()=>{stop=true;el('stop').disabled=true;};
    try{
      const data=await invoke('get_save_manager_catalog');
      if(!host.isConnected)return;
      if(!data?.ok||!Array.isArray(data.slots))throw Error('槽位目录不可用。');
      for(const s of data.slots){
        if(!s?.profile||!/^slot\d+$/i.test(s.slot)||!Array.isArray(s.files))continue;
        for(const f of s.files.filter(f=>/^game\d+\.sav$/i.test(f.name))){
          const source={profile:s.profile,slot:s.slot,file:f.name},name=slotLabel(s)+' · '+f.name;
          const option=new Option(name,String(worlds.length));
          option.title=s.profile;
          el('world').add(option);worlds.push({name,source});
        }
      }
      say(worlds.length?'找到 '+worlds.length+' 份世界文件。可选择一份或核对全部。':'没有可核对的存档。');
    }catch(e){say(String(e?.message||e),true);}finally{busy=false;controls();}
  };
})();

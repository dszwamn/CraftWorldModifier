// The two sides may be unrelated. A match describes an outline in one
// file only, and a count at a coordinate does not identify an instance.
(() => {
  'use strict';
  const nat=(n,max=200000)=>Number.isSafeInteger(n)&&n>=0&&n<=max;
  const text=s=>typeof s==='string'&&s.length>0;
  const same=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
  const key=o=>o.id+'@'+o.col+','+o.row;
  const position=(x,y)=>'('+x+', '+y+')';
  const outsideKey=o=>o.id==='frostling_camp'&&o.row===-1&&o.on_map===false;
  function outsideRows(d){
    const keyed=new Map();
    for(const [i,s] of [d.before,d.after].entries())for(const o of s.outside){
      const k=key(o);
      if(!keyed.has(k))keyed.set(k,{...o,before:[],after:[]});
      keyed.get(k)[i?'after':'before'].push(o.serial);
    }
    const groups=[...keyed.values()].sort((a,b)=>a.col-b.col);
    for(const o of groups)for(const a of [o.before,o.after])a.sort((x,y)=>x-y);
    return groups;
  }
  function valid(report,grid,objects){
    if(!report?.ok)return report?.ok===false&&text(report.error);
    const {width:w,height:h,rows,before,after}=report;
    const side=s=>s&&nat(s.registered,512)&&nat(s.matches,s.registered)&&nat(s.candidates,s.registered-s.matches)&&
      nat(s.moving,20000)&&(s.warning===null||text(s.warning))&&
      Array.isArray(s.outside)&&s.outside.length+s.moving<=20000;
    if(report.ok!==true||report.read_only!==true||report.same_world_confirmed!==false||
      report.ownership_confirmed!==false||report.can_delete!==false||
      !side(before)||!side(after)||!nat(w,1000)||!nat(h,1000)||w*h===0||w*h>200000||
      !Array.isArray(rows)||rows.length>before.matches+after.matches)return false;
    if(report.local_only!==!!(before.outside.length||after.outside.length))return false;
    const excluded=[new Map(),new Map()];
    for(const [i,s] of [before,after].entries())for(const o of s.outside){
      if(!o||!outsideKey(o)||!nat(o.col,w-1)||o.moving!==false||!text(o.name)||
        !nat(o.serial,4294967294)||!o.serial||excluded[i].has(o.serial))return false;
      excluded[i].set(o.serial,key(o));
    }
    if(grid?.ok&&(grid.width!==w||grid.height!==h))return false;
    if(objects?.ok&&(objects.before_rooms!==before.registered||objects.after_rooms!==after.registered||
      objects.before_count<before.moving+excluded[0].size||objects.after_count<after.moving+excluded[1].size))return false;
    const seen=[new Set(),new Set()];
    const map=grid?.ok&&!grid.changedLayers?new Map(grid.cells.map(r=>[r[0],r])):null;
    const changes=objects?.ok?new Map(objects.rows.map(o=>[key(o),o])):null;
    if(changes){
      const off=new Map(outsideRows(report).map(o=>[key(o),o]));
      for(const o of objects.rows){
        if(!o.on_map&&!off.has(key(o)))return false;
        for(const [i,ids] of [o.before,o.after].entries())for(const id of ids)
          if(excluded[i].has(id)&&excluded[i].get(id)!==key(o))return false;
      }
      for(const [k,o] of off){
        const change=changes.get(k);
        if(change?!same(o.before,change.before)||!same(o.after,change.after):!same(o.before,o.after))return false;
      }
    }
    const serials=a=>Array.isArray(a)&&a.length<=20000&&a.every((n,i)=>nat(n,4294967294)&&n>0&&(!i||a[i-1]<n));
    const reg=(v,n)=>Array.isArray(v)&&v.length<=n&&v.every((a,i)=>nat(a,n-1)&&(!i||v[i-1]<a));
    for(const r of rows){
      if(!r||!text(r.label)||(r.before_index===null&&r.after_index===null))return false;
      for(const [i,n] of [r.before_index,r.after_index].entries()){
        if(n===null)continue;
        if(!nat(n,(i?after:before).registered-1)||seen[i].has(n))return false;
        seen[i].add(n);
      }
      const both=r.before_index!==null&&r.after_index!==null;
      if(!nat(r.col,w-1)||!nat(r.row,h-1)||!nat(r.width,400)||!nat(r.height,400)||
        r.col+r.width>w||r.row+r.height>h||!nat(r.cells,r.width*r.height)||r.cells===0||
        !nat(r.total,r.cells*2)||r.total<r.cells||![r.unchanged,r.emptied,r.filled,r.replaced].every(n=>nat(n,r.total))||
        r.total!==r.unchanged+r.emptied+r.filled+r.replaced||
        (r.before_index!==null&&r.filled)||(r.after_index!==null&&r.emptied)||(both&&r.replaced)||
        !nat(r.distant,w*h)||!nat(r.distant_populated,w*h)||
        r.comparable!==(!report.local_only&&r.distant_populated>0&&r.distant<=Math.floor(r.distant_populated/1000))||
        !nat(r.adjacent_total,w*h*2)||!nat(r.near_lost,20000)||!nat(r.near_gained,20000)||
        !Array.isArray(r.layers)||r.layers.length!==Math.min(256,r.total-r.unchanged)||
        !Array.isArray(r.adjacent)||r.adjacent.length!==Math.min(256,r.adjacent_total)||
        !Array.isArray(r.objects)||!r.objects.length||r.objects.length>20000)return false;
      const inside=(x,y,margin=0)=>nat(x,w-1)&&nat(y,h-1)&&x>=r.col-margin&&y>=r.row-margin&&
        x<r.col+r.width+margin&&y<r.row+r.height+margin;
      const positions=new Set(),anchors=new Set();
      let cleared=0,filled=0,swapped=0;
      for(const [near,list] of [r.layers,r.adjacent].entries())for(const entry of list){
        if(!Array.isArray(entry)||entry.length!==5)return false;
        const [x,y,k,a,b]=entry,i=y*w+x;
        if(!inside(x,y,near)||!nat(k,1)||positions.has(i*2+k)||![a,b].every(t=>t===null||text(t))||
            a?.toLowerCase()===b?.toLowerCase())return false;
        positions.add(i*2+k);
        if(grid?.changedLayers){
          const change=grid.changedLayers.get(i*2+k);
          if(!change||change[0]!== (a?.toLowerCase()??'')||change[1]!== (b?.toLowerCase()??''))return false;
        }
        if(map){
          const row=map.get(i);
          const name=n=>grid.names[n]?.id?.toLowerCase()||null;
          if(!row||name(row[1+k])!==(a?.toLowerCase()??null)||name(row[3+k])!==(b?.toLowerCase()??null))return false;
        }
        if(!near){if(!a)filled++;else if(!b)cleared++;else swapped++;}
      }
      if(cleared>r.emptied||filled>r.filled||swapped>r.replaced)return false;
      for(const o of r.objects){
        if(!o||!text(o.id)||!text(o.name)||!inside(o.col,o.row)||anchors.has(key(o))||
          !serials(o.before)||!serials(o.after)||!reg(o.rooms_before,before.registered)||!reg(o.rooms_after,after.registered)||
          ![o.other_before,o.other_after,o.elsewhere].every(n=>nat(n,20000))||
          (r.before_index!==null&&(o.before.length!==1||!o.rooms_before.includes(r.before_index)))||
          (r.after_index!==null&&(o.after.length!==1||!o.rooms_after.includes(r.after_index))))return false;
        if(o.before.some(n=>excluded[0].has(n))||o.after.some(n=>excluded[1].has(n)))return false;
        const u=o.other_use,source=r.before_index===null?1:0;
        const id=(source?o.after:o.before)[0],out=excluded[1-source].get(id);
        const other=source?o.before:o.after;
        if(!window.CTWObjectDelta.markerFits(o.marker,id,other))return false;
        if(out&&(!u||out!==key(u)))return false;
        if(u!==null&&(!u||!text(u.id)||!nat(u.col,w-1)||key(u)===key(o)||u.serial!==id||
          (out?!outsideKey(u):u.on_map!==true||!nat(u.row,h-1))))return false;
        if(changes){
          const change=changes.get(key(o));
          if(o.marker==='same'&&change?.changed_markers?.includes(id))return false;
          if((o.marker==='changed'||o.marker==='elsewhere')&&other.includes(id)&&!change?.changed_markers?.includes(id))return false;
          if(change?change.moving||!same(o.before,change.before)||!same(o.after,change.after):!same(o.before,o.after))return false;
        }
        anchors.add(key(o));
      }
    }
    return seen[0].size===before.matches&&seen[1].size===after.matches;
  }
  function projectGrid(r){
    const changedLayers=new Map();
    for(const [side,,i,old,,now] of r.layers){
      if(side<2&&old!==now)changedLayers.set(i*2+side,[r.materials[old].toLowerCase(),r.materials[now].toLowerCase()]);
    }
    return {ok:true,width:r.width,height:r.height,changedLayers};
  }
  const formatReg=a=>a.length?a.map(k=>k+1).join('、'):'无';
  function present(d,q,escape,grid){
    const labels=new Map((grid?.names||[]).map(n=>[n.id.toLowerCase(),n.title]));
    const parts=d.rows.map(r=>{
      const changes=r.total-r.unchanged;
      const desc=n=>n===null?'未吻合':'登记 '+(n+1);
      const fixed=r.objects.filter(o=>o.before.length===1&&o.after.length===1);
      const sameSerial=fixed.filter(o=>o.before[0]===o.after[0]).length;
      const detail=r.objects.map(o=>{
        const notes=[window.CTWObjectDelta.markerText[o.marker]];
        if(o.before.length>1||o.after.length>1)notes.push('同名同格重复');
        if(o.before.length===1&&o.after.length===1&&o.before[0]!==o.after[0])notes.push('原位换号');
        if(o.other_before||o.other_after)notes.push('同格其他 '+o.other_before+' → '+o.other_after);
        if(o.rooms_before.length>1||o.rooms_after.length>1)notes.push('登记重叠 '+formatReg(o.rooms_before)+' → '+formatReg(o.rooms_after));
        if(o.elsewhere)notes.push('异位同类'+(r.before_index===null?'减少 ':'增加 ')+o.elsewhere);
        if(o.other_use)notes.push('另侧同号 '+(o.other_use.on_map?'':'图外 ')+o.other_use.id+' '+position(o.other_use.col,o.other_use.row));
        const ids=a=>a.length?a.map(n=>'#'+n).join('、'):'无';
        const equal=same(o.before,o.after);
        const stable=equal&&o.marker==='same';
        return [position(o.col,o.row)+' '+o.name+' · '+o.id,equal?ids(o.before)+' · 原位同号':ids(o.before)+' → '+ids(o.after),notes.join(' · '),stable];
      });
      const material=n=>n===null?'空':labels.get(n.toLowerCase())||n;
      const layer=([x,y,k,a,b])=>[position(x,y)+(k?' 内层':' 前景'),material(a)+' → '+material(b),''];
      const targets=r.layers.map(layer),near=r.adjacent.map(layer);
      const origin=r.label+' '+position(r.col,r.row);
      const pair=desc(r.before_index)+' → '+desc(r.after_index);
      const shape=r.cells+' 格 · '+r.total+' 层';
      const tags=['变空 '+r.emptied,'填入 '+r.filled,'替换 '+r.replaced];
      const sides=changes?tags.filter((s,i)=>[r.emptied,r.filled,r.replaced][i]).join(' · '):'材质均相同';
      const anchors='同名同格 '+fixed.length+' / '+r.objects.length;
      const bystanders='其他图层 '+r.adjacent_total+' · 附近对象 −'+r.near_lost+' / +'+r.near_gained;
      const far='远处变化 '+r.distant+' 格'+(d.local_only?' · 含图外记录，不判断全图可比性':r.comparable?'':' · 远处地形无法确认可比性');
      const searchable=[origin,pair,shape,sides,anchors,bystanders,far,...detail.flat(),...targets.flat(),...near.flat(),...r.layers.flat(),...r.adjacent.flat()].join(' ').toLowerCase();
      return {r,origin,pair,shape,sides,anchors,bystanders,far,changes,sameSerial,detail,targets,near,searchable};
    });
    for(const o of outsideRows(d)){
      const ids=a=>a.length?a.map(n=>'#'+n).join('、'):'无';
      const origin=o.name+' '+position(o.col,o.row);
      const pair=ids(o.before)+' → '+ids(o.after);
      parts.push({outside:true,origin,pair,id:o.id,searchable:['图外',origin,pair,o.id].join(' ').toLowerCase()});
    }
    const terms=q.replaceAll('，',',').replace(/,\s+/g,',').split(/\s+/);
    const rows=parts.filter(p=>terms.every(t=>p.searchable.replace(/,\s+/g,',').includes(t)));
    const group=(title,list,total=list.length)=>!list.length?'':`<div class="sd-group"><b>${title} · ${total}${total>list.length?'（仅列前 '+list.length+' 条）':''}</b>
      ${list.map(([k,v,n,stable])=>'<div><span>'+escape(k)+'</span>'+(stable?'<span>'+escape(v)+'</span>':'<strong>'+escape(v)+'</strong>')+'<small>'+escape(n)+'</small></div>').join('')}</div>`;
    const format=p=>p.outside?[`<div class="sd-outside"><b>图外 · ${escape(p.origin)}</b>
      <small>${escape(p.id)}</small><span>${escape(p.pair)}</span></div>`]:[`<details class="sd-room"><summary>
      <span><b>${escape(p.origin)}</b><small>${escape(p.pair)}</small></span>
      <span>${p.shape}<small>${p.sides}</small></span>
      <span>${p.anchors}<small>${p.bystanders}</small></span>
    </summary><div class="sd-info">${p.far} · 原位同号 ${p.sameSerial} 个。序号或记录标记相同，均不能证明是同一对象。</div>
    ${group('模板图层变化',p.targets,p.changes)}${group('固定对象',p.detail)}
    ${group('未计入模板的图层变化（含外围一格）',p.near,p.r.adjacent_total)}</details>`];
    const a=d.before,b=d.after;
    const warning=[...new Set([a.warning,b.warning].filter(Boolean))].join(' · ');
    const scope=d.local_only?'仅核对图内 · 图外记录 '+a.outside.length+' → '+b.outside.length+'，单列原坐标。':'';
    const summary=scope+'逐层吻合 '+a.matches+' → '+b.matches+' · 候选 '+a.candidates+' → '+b.candidates+
      ' · 排除移动对象 '+a.moving+' → '+b.moving+'。以任一侧吻合的模板复核，未确认归属。'+(warning?' '+warning:'');
    return {rows,format,summary};
  }
  // Bind the optional whole-list comparison to the two exact files behind
  // the open room list. Never jump by room label or by coordinates alone.
  function confirmList(out,source,reference,backup,map,report){
    const d=out?.rooms;
    const matches=(a,b)=>Object.keys(a).every(k=>a[k]===b?.[k]);
    if(!out?.ok||out.read_only!==true||out.live!==false||out.can_delete!==false||out.ownership_confirmed!==false||
      !matches(source,out.source)||!matches(reference,out.backup)||d?.ok!==true||!valid(d,null,backup)||
      d.width!==map.width||d.height!==map.height||d.after.matches!==report.matches||
      d.after.candidates!==report.near||d.after.moving!==report.moving||
      !Array.isArray(out.template_keys)||out.template_keys.length!==report.rooms.length||
      !report.rooms.every((r,i)=>out.template_keys[i]===(r.template_key??null)))return false;
    const materials=new Map(map.materials.map(m=>[m.id,m.name]));
    for(const r of d.rows){
      const room=r.after_index===null?null:report.rooms[r.after_index];
      if(room){
        const t=room.template;
        if(!t||!matches(room.bounds,r)||r.total!==t.front_only+t.inner_only+t.both*2||
          r.cells!==t.front_only+t.inner_only+t.both||r.objects.length!==room.anchors.length)return false;
        const records=new Map(room.anchors.map(i=>[key(report.objects[i]),report.objects[i].serial]));
        if(!r.objects.every(o=>records.get(key(o))===o.after[0]))return false;
      }
      for(const [x,y,layer,,after] of [...r.layers,...r.adjacent]){
        const id=map.tiles[y*map.width+x][layer];
        if((id===65535?null:materials.get(id))!==after)return false;
      }
    }
    return true;
  }
  function tags(r){
    if(!r)return ['outside'];
    const types=[];
    if(r.filled||r.objects.some(o=>!o.before.length&&o.after.length))types.push('added');
    if(r.total!==r.unchanged)types.push('layers');
    if(r.objects.some(o=>o.marker!=='same'||!same(o.before,o.after)))types.push('objects');
    if(r.adjacent_total||r.near_gained||r.near_lost||r.objects.some(o=>o.other_before!==o.other_after))types.push('near');
    if(r.before_index===null||r.after_index===null)types.push('match');
    if(types.length)types.push('changed');
    return types;
  }
  async function open({invoke,source,backup,map,report,escape,host,active,jump,survey}){
    const main=host.querySelector('#sr-main'),title=host.querySelector('.sr-title'),foot=host.querySelector('#sr-foot');
    if(main.hidden||host.querySelector('#sr-recent'))return;
    const prior=foot.textContent;
    const panel=document.createElement('section');
    panel.id='sr-recent';
    panel.innerHTML=`<div class="sr-title"><strong>备份 → 当前存档</strong>
       <input type="search" id="rh-query" placeholder="名称、坐标、材质或 #序号" aria-label="搜索房间对照">
       <select id="rh-scope" aria-label="房间变化类型"></select>
       <button class="btn" id="rh-back">返回列表</button></div>
       <p class="help" id="rh-summary" role="status">正在核对两份存档的房间轮廓和固定对象…</p>
       <div id="rh-rows"></div>`;
    main.hidden=title.hidden=true;
    foot.before(panel);
    const current=()=>active()&&panel.isConnected;
    const el=k=>panel.querySelector('#rh-'+k);
    const close=()=>{
      panel.remove();main.hidden=title.hidden=false;foot.textContent=prior;foot.title=prior;
      host.querySelector('#sr-history').focus();
    };
    el('back').onclick=close;
    el('query').disabled=el('scope').disabled=true;
    foot.textContent=foot.title='仅按逐层吻合的模板对照。附近图层、同格其他记录与移动对象单列，未确认归属。';
    const reference={size:backup.size,modified_ms:backup.modified_ms,sha256:backup.sha256};
    try{
      const out=await invoke('review_save_room_changes',{source,backup:reference});
      if(!current())return;
      if(!confirmList(out,source,reference,backup,map,report))throw Error(out?.error||'房间、图层或备份与当前地图不一致，请重读存档。');
      if(survey&&survey.details.comparison!==out.comparison)throw Error('筛查后模板或对照结果有变化，请重新筛查。');
      const d=out.rooms;
      const labels={names:map.materials.map(m=>({id:m.name,title:m.title||m.name}))};
      const all=present(d,'',escape,labels);
      const groups=new Map(all.rows.map(p=>[p.r,tags(p.r)]));
      const count=k=>all.rows.filter(p=>!k||groups.get(p.r).includes(k)).length;
      for(const [k,label] of [['','全部'],['changed','有变化'],['added','填入层或新增对象'],['layers','模板图层变化'],
        ['objects','固定对象变化'],['near','周边变化'],['match','单侧吻合'],['outside','图外记录']]){
        if(k!=='outside'||d.local_only)el('scope').add(new Option(label+' · '+count(k),k));
      }
      el('scope').value=survey&&count('added')?'added':count('changed')?'changed':'';
      el('query').disabled=el('scope').disabled=false;
      const order=reference.modified_ms>=source.modified_ms?'时间顺序不明，仅作两侧对照。':'';
      el('summary').textContent=order+all.summary;
      const rows=el('rows');
      function render(){
        const filter=el('scope').value;
        const terms=el('query').value.trim().toLowerCase().replaceAll('，',',').replace(/,\s+/g,',').split(/\s+/);
        const visible=all.rows.filter(p=>(!filter||groups.get(p.r).includes(filter))&&
          terms.every(t=>/^#\d+$/.test(t)?p.searchable.match(/#\d+/g)?.includes(t):
            p.searchable.replace(/,\s+/g,',').includes(t)));
        rows.innerHTML=visible.map(p=>{
          const r=p.r,index=r?.after_index;
          const go=index!=null?`<button class="btn small soft" data-rh-room="${index}">查看登记 ${index+1}</button>`:'';
          return '<article>'+all.format(p).join('')+go+'</article>';
        }).join('')||'<p class="help">没有符合条件的房间或图外记录。</p>';
        rows.scrollTop=0;
        foot.textContent=foot.title='显示 '+visible.length+' / '+all.rows.length+' 条 · 匹配图层变化 '+count('layers')+
          ' 处房间 · 固定对象变化 '+count('objects')+' 处房间。附近变化不计入模板。';
      }
      el('query').oninput=el('scope').onchange=render;
      rows.onclick=e=>{
        const b=e.target.closest('[data-rh-room]');
        if(!b||!current())return;
        const index=Number(b.dataset.rhRoom);
        if(report.rooms[index]?.state!=='matched')return;
        close();jump(index);
      };
      render();
    }catch(e){if(current()){
      el('summary').textContent=e?.message||String(e);
      el('summary').classList.add('gold');
    }}
  }
  window.CTWRoomDelta=Object.freeze({valid,present,projectGrid,open});
})();

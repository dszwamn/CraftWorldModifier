// Interaction state belongs to this one dialog. It never invokes the game.
// Only the reviewed action in live-data.js can submit a copy or deletion.
window.CTWObjectManager=(()=>{
  const LIMIT=32,side=13;
  const same=(a,b)=>a&&b&&a.row===b.row&&a.col===b.col;
  const serial=p=>'#'+(p.serial||'—');
  const copyList=list=>list.map(p=>p&&{col:p.col,row:p.row});
  const point=(x,y)=>Number.isSafeInteger(x)&&Number.isSafeInteger(y)?{col:x,row:y}:null;
  function mount({host,managed,canUse,checked,valid,overview,cell,onChange,filter,copy,find,groupName,singleOnly,compatible}){
    const q=s=>host.querySelector(s);
    const list=q('.object-groups'),plan=q('.object-plan'),action=find('action'),tools=q('.object-tools');
    const x=find('left'),y=find('top'),destination=find('destination'),picker=find('pick-map');
    const button=(text,attr,cls='btn small')=>'<button type="button" class="'+cls+'" data-'+attr+'>'+text+'</button>';
    const newBox=(name,markup)=>{
      const el=document.createElement('div');el.className=name;el.innerHTML=markup;return el;
    };
    const pair=plan.querySelector('.row-between');
    host.classList.add('om-live');
    host.closest('.dialog').classList.add('om-dialog');
    host.querySelector('p.help').hidden=true;
    find('search').placeholder='名称、ID、#编号或列,行';
    const liveOnly=button('仅已接入类型','object-live-only');
    tools.insertAdjacentHTML('beforeend',liveOnly);
    tools.append(find('refresh'));
    find('live-only').setAttribute('aria-pressed',String(managed));
    find('live-only').onclick=()=>{
      if(busy)return;
      find('live-only').setAttribute('aria-pressed',String(!onlyLive()));
      filter();
    };
    const onlyLive=()=>find('live-only').getAttribute('aria-pressed')==='true';
    const layout=newBox('om-layout','');
    list.before(layout);
    layout.append(list,plan);
    action.options[0].textContent='删除所选';
    action.options[1].textContent='复制所选';
    action.setAttribute('aria-label','操作类型');
    pair.classList.add('om-toolbar');
    pair.prepend(action);
    find('clear').insertAdjacentHTML('beforebegin',button('全选可删除','object-select-visible','textbtn'));
    find('clear').textContent='清空';
    const options=find('preview').parentElement,actions=find('apply').parentElement;
    const bar=newBox('om-copy',button('整组平移','copy-layout="group"','')+
      button('逐个选点','copy-layout="individual"','')+'<label>列</label><label>行</label>'+
      button('撤销','copy-undo','textbtn')+button('清空落点','copy-clear','textbtn'));
    destination.replaceChildren(bar);
    const labels=bar.querySelectorAll('label');
    labels[0].append(x);labels[1].append(y);
    x.placeholder='X';y.placeholder='Y';
    const slots=newBox('om-slots','');
    slots.setAttribute('aria-label','选择要调整落点的原对象');
    const guide=newBox('om-guide','');
    picker.before(slots,guide);
    const source=newBox('om-source',
      '<div class="om-map"><canvas data-object-source-map tabindex="0" aria-label="点选或框选地图对象"></canvas>'+
      '<canvas data-object-source-zoom tabindex="0" aria-label="放大选择对象"></canvas></div>'+
      '<div class="om-key"><span>可选</span><span>已选</span><span>保留</span><span data-object-hover></span></div>'+
      '<div data-object-overlap hidden></div>');
    picker.before(source);
    const footer=newBox('om-footer','');
    const summary=newBox('om-last',''),interruption=newBox('om-last om-interruption','');
    interruption.setAttribute('role','status');
    host.append(interruption);
    interruption.hidden=summary.hidden=true;
    plan.append(summary,footer);
    footer.append(find('preview'),actions);
    actions.classList.add('om-actions');
    options.classList.add('om-destination');
    find('confirm').classList.add('om-confirm');
    const mapView=find('source-map'),lens=find('source-zoom'),overlap=find('overlap');
    const surface=mapView.getContext('2d'),zoom=lens.getContext('2d');
    let map=null,rows=[],shown=[],busy=false,current=[],allowed=[],bulk=[],first=null,center=null;
    let base=null,drag=null,skipClick=false,left=0,top=0,stamp='';
    let indexed=null,cells=new Map();
    let individual=false,active=0,points=[],history=[],focus=null;
    const keys=()=>[...checked];
    const typed=()=>point(x.valueAsNumber,y.valueAsNumber);
    const set=p=>{x.value=p?.col??'';y.value=p?.row??'';};
    const setNote=t=>{find('hover').textContent=t;};
    const clearOverlap=()=>{overlap.hidden=true;overlap.replaceChildren();};
    const setQuality=()=>{surface.imageSmoothingEnabled=zoom.imageSmoothingEnabled=false;};
    const status=t=>{guide.textContent=t;};
    function resetCopy(){
      individual=false;history=[];active=0;points=[];focus=null;set(null);
    }
    function reset(){
      interruption.hidden=summary.hidden=true;summary.replaceChildren();interruption.replaceChildren();
      resetCopy();stamp='';map=base=first=center=drag=null;rows=[];shown=[];current=[];allowed=[];bulk=[];
      clearOverlap();
    }
    function show(matches){
      shown=matches;
      summary.hidden=true;clearOverlap();
      if(!checked.size)center=null;
    }
    function update(snapshot,all,waiting,review,confirming,restriction){
      busy=waiting;
      const enabled=!!snapshot&&!plan.hidden;
      const mode=copy(),n=checked.size;
      const changed=map!==snapshot;
      if(changed){
        const visible=shown;reset();shown=visible;map=snapshot;rows=all;
        if(map&&Array.isArray(map.front)&&map.width*map.height===map.front.length){
          base=overview(map);
          const scale=Math.min(28,Math.max(2,Math.ceil(1050/map.width)));
          mapView.width=map.width*scale;mapView.height=map.height*scale;
          lens.width=lens.height=side*32;
          setQuality();
        }
      }
      const order=keys(),id=JSON.stringify([mode,order]);
      if(id!==stamp){
        summary.hidden=true;
        const previous=current;
        current=order.map(i=>rows[i]);
        const keepGroup=mode&&stamp&&JSON.parse(stamp)[0]&&!individual;
        const at=keepGroup?typed():null;
        const old=individual&&mode?new Map(previous.map((o,i)=>[o,points[i]])):null;
        resetCopy();
        if(at&&current.length)set(at);
        if(old&&n>1){
          individual=true;points=current.map(o=>old.get(o)||null);
          active=Math.max(0,points.findIndex(p=>!p));set(points[active]);
        }
        stamp=id;
        const recent=current.find(o=>!previous.includes(o));
        if(recent)center=recent;
        clearOverlap();
      }
      find('live-only').disabled=waiting;
      if(!enabled)return;
      if(indexed!==shown){
        cells.clear();indexed=shown;
        for(const i of shown){
          const key=rows[i].row*map.width+rows[i].col;
          if(!cells.has(key))cells.set(key,[]);
          cells.get(key).push(i);
        }
      }
      first=rows[shown[0]]||null;
      allowed=shown.filter(i=>canUse(rows[i],mode));
      bulk=allowed.filter(i=>!singleOnly(rows[i]));
      const sel=find('select-visible');
      sel.textContent=(mode?'全选可复制':'全选可删除')+' · '+bulk.length;
      sel.title=bulk.length>LIMIT?'一次可选 32 项，请筛选或在地图上框选':'只选当前范围中可批量操作的对象，跳过仅限单个的类型';
      sel.disabled=waiting||!bulk.length||bulk.length>LIMIT;
      find('preview').textContent=mode?'预览复制':'预览删除';
      find('apply').textContent=mode?'应用复制…':'应用删除…';
      find('apply').classList.toggle('om-delete',!mode);
      find('confirm').classList.toggle('om-delete',!mode);
      find('preview').hidden=!!review||!!confirming;
      find('check').textContent='复核';
      find('export').textContent='导出对照表';
      find('export').hidden ||= !!review?.custom_copy||review?.exportable===false;
      host.dataset.operation=mode?'copy':'remove';
      const placing=mode&&n>0&&n<=LIMIT&&current.every(o=>canUse(o,true,n));
      source.hidden=placing||!base;
      options.hidden=!mode;
      destination.hidden=!mode;
      const supported=placing&&n>1;
      for(const b of bar.querySelectorAll('[data-copy-layout]')){
        b.disabled=waiting||!supported;
        b.hidden=n<2;
        b.setAttribute('aria-pressed',String(b.dataset.copyLayout===(individual?'individual':'group')));
      }
      q('[data-copy-clear]').disabled=waiting||!n||!(individual?points.some(Boolean):x.value!==''||y.value!=='');
      q('[data-copy-undo]').disabled=waiting||!history.length;
      slots.hidden=!individual||!placing;
      if(!slots.hidden&&!base)drawSlots();
      if(restriction)status(restriction);
      else if(n>LIMIT)status('一次最多操作 32 个对象。请缩小范围或取消部分勾选。');
      else if(placing){
        status(individual?'按编号依次点击空格。点击编号可重选该项，右键定位放大图。':
          n>1?'点击目标区域的左上角，所有副本保留相对位置。也可切换到逐个选点。':
          '点击空格放置副本，右图可微调。青色圈为原件，金色为副本，红色为冲突。');
      }else if(!base)status('当前没有地图预览，可按左侧坐标勾选对象。');
      else if(!shown.length)status('没有符合条件的对象，请调整筛选。');
      else if(mode&&n)status('所选类型仅支持坐标预览，请输入起点。');
      else status('点选或拖框添加，再点取消。右键定位放大图，按住 Alt 框选可减选。'+
        (bulk.length<allowed.length?'全选和框选会跳过仅限单个的对象。':''));
      if(!source.hidden)drawSource();
    }
    find('select-visible').onclick=()=>{
      if(busy||!bulk.length||bulk.length>LIMIT)return;
      checked.clear();bulk.forEach(i=>checked.add(i));onChange();
    };
    function drawSource(){
      if(!base||!map||source.hidden)return;
      const {width:w,height:h}=map,pitch=mapView.width/w;
      const at=center||first||{col:w>>1,row:h>>1};
      left=Math.max(0,Math.min(w-side,at.col-(side>>1)));
      top=Math.max(0,Math.min(h-side,at.row-(side>>1)));
      const cols=Math.min(side,w),lines=Math.min(side,h);
      surface.fillStyle=zoom.fillStyle='#14262d';
      surface.fillRect(0,0,mapView.width,mapView.height);
      surface.drawImage(base,0,0,mapView.width,mapView.height);
      zoom.fillRect(0,0,lens.width,lens.height);
      zoom.drawImage(base,left*base.width/w,top*base.height/h,cols*base.width/w,lines*base.height/h,0,0,cols*32,lines*32);
      zoom.strokeStyle='#10161b88';zoom.lineWidth=1;
      for(let i=0;i<side;i++){
        zoom.beginPath();zoom.moveTo(i*32+.5,0);zoom.lineTo(i*32+.5,lens.height);
        zoom.moveTo(0,i*32+.5);zoom.lineTo(lens.width,i*32+.5);zoom.stroke();
      }
      surface.strokeStyle='#ffffffd6';surface.lineWidth=2;
      surface.strokeRect(left*pitch,top*pitch,cols*pitch,lines*pitch);
      const usable=new Set(allowed);
      const marked=new Map(keys().map((idx,j)=>[idx,j+1]));
      const dot=(i,n)=>{
        const o=rows[i],color=n?'#ffca72':usable.has(i)?'#95dcff':'#8d979b';
        const px=(o.col+.5)*pitch,py=(o.row+.5)*pitch;
        surface.beginPath();surface.arc(px,py,Math.max(n?9:6,pitch*.36),0,Math.PI*2);
        surface.fillStyle=color;surface.fill();
        surface.strokeStyle=n?'#fff':'#122028';surface.lineWidth=2;surface.stroke();
        if(o.col<left||o.row<top||o.col>=left+cols||o.row>=top+lines)return;
        const x=(o.col-left)*32,y=(o.row-top)*32;
        zoom.fillStyle=color;zoom.fillRect(x+3,y+3,26,26);
        if(n){
          zoom.fillStyle='#13191a';zoom.font='bold 19px sans-serif';zoom.textBaseline='middle';zoom.textAlign='center';
          zoom.fillText(String(n),x+16,y+17);
        }
      };
      for(const i of shown)if(!marked.has(i))dot(i,0);
      for(const [i,n] of marked)dot(i,n);
      if(drag?.moved){
        const {start:a,last:b,view}=drag,isDetail=view===lens;
        const pen=isDetail?zoom:surface,scale=isDetail?32:pitch;
        const rect=[(Math.min(a.col,b.col)-(isDetail?left:0))*scale,(Math.min(a.row,b.row)-(isDetail?top:0))*scale,
          (Math.abs(a.col-b.col)+1)*scale,(Math.abs(a.row-b.row)+1)*scale];
        pen.strokeStyle=drag.subtract?'#fa8274':'#ffd074';pen.fillStyle=drag.subtract?'#ed6f5e35':'#ffcb6b35';
        pen.lineWidth=2;pen.fillRect(...rect);pen.strokeRect(...rect);
      }
    }
    function cursor(e){
      if(!map||!base)return null;
      const z=e.currentTarget===lens;
      const pos=cell(e,e.currentTarget,z?{width:side,height:side}:map);
      if(!pos)return null;
      const p={col:pos[0]+(z?left:0),row:pos[1]+(z?top:0)};
      return valid(map,p)?p:null;
    }
    // Overview dots may be wider than one tile. Test only the visible disc,
    // preferring the exact tile. The magnifier always picks the precise cell.
    function hitsAt(p,e){
      const exact=cells.get(p.row*map.width+p.col);
      if(exact||e.currentTarget!==mapView)return exact||[];
      const rect=mapView.getBoundingClientRect(),pitch=mapView.width/map.width;
      if(pitch>=20)return [];
      const x=(e.clientX-rect.left)*mapView.width/rect.width;
      const y=(e.clientY-rect.top)*mapView.height/rect.height;
      const margin=Math.ceil(10/pitch);
      const hits=[];
      for(let j=Math.max(0,p.row-margin);j<=Math.min(map.height-1,p.row+margin);j++){
        for(let i=Math.max(0,p.col-margin);i<=Math.min(map.width-1,p.col+margin);i++){
          const at=cells.get(j*map.width+i);
          if(!at)continue;
          if(Math.hypot(x-(i+.5)*pitch,y-(j+.5)*pitch)<=Math.max(pitch*.36,at.some(idx=>checked.has(idx))?9:6))
            hits.push(...at);
        }
      }
      return hits;
    }
    function toggle(i){
      if(busy||!shown.includes(i))return;
      if(checked.has(i))checked.delete(i);
      else if(!allowed.includes(i))return status('此项当前仅可查看，可在列表中单独勾选核对。');
      else if(checked.size>=LIMIT)return status('一次最多操作 32 个对象，请先减少勾选。');
      else if(!compatible(new Set([...checked,i])))return status('此类对象仅可单独操作，请先清空选择。');
      else checked.add(i);
      onChange();
    }
    function pick(p,e){
      if(busy||!p)return;
      const zoomed=e.currentTarget===lens;
      if(!zoomed)center=p;
      clearOverlap();
      const previous=firstAtLens(),hits=hitsAt(p,e);
      if(hits.length===1)toggle(hits[0]);
      else if(hits.length>1){
        overlap.hidden=false;
        for(const i of hits){
          const b=document.createElement('button');
          b.type='button';b.className='btn small';
          b.textContent=(groupName(rows[i].id)||rows[i].id)+' '+serial(rows[i])+' ('+rows[i].col+', '+rows[i].row+')';
          b.onclick=()=>toggle(i);overlap.append(b);
        }
        status('这里有多个对象，请在下方按编号选择。');
      }
      if(zoomed)center=previous;
      drawSource();
    }
    const firstAtLens=()=>({col:left+(side>>1),row:top+(side>>1)});
    function box(a,b,subtract){
      const inside=o=>o.col>=Math.min(a.col,b.col)&&o.col<=Math.max(a.col,b.col)&&
        o.row>=Math.min(a.row,b.row)&&o.row<=Math.max(a.row,b.row);
      const next=new Set(checked);
      for(const i of subtract?shown:bulk)if(inside(rows[i]))subtract?next.delete(i):next.add(i);
      if(!compatible(next)){drawSource();return status('已选仅限单个操作的对象，请先清空选择。');}
      if(next.size>LIMIT){drawSource();return status('框内超过 32 个对象，已保留原选择，请缩小范围。');}
      checked.clear();next.forEach(i=>checked.add(i));onChange();
    }
    for(const view of [mapView,lens]){
      view.addEventListener('contextmenu',e=>{
        e.preventDefault();
        const p=cursor(e);
        if(!busy&&p){center=p;clearOverlap();drawSource();}
      });
      view.addEventListener('pointerdown',e=>{
        skipClick=false;
        const p=cursor(e);
        if(busy||!p||!e.isPrimary||e.button!==0)return;
        drag={view,start:p,last:p,pointer:e.pointerId,x:e.clientX,y:e.clientY,subtract:e.altKey,moved:false};
        view.setPointerCapture(e.pointerId);
      });
      view.addEventListener('pointermove',e=>{
        const p=cursor(e);
        if(!p)return;
        const hits=hitsAt(p,e),at=hits.length===1?rows[hits[0]]:p;
        setNote('('+at.col+', '+at.row+')'+(hits.length===1?' '+serial(at):hits.length?' · '+hits.length+' 个':''));
        if(busy||drag?.pointer!==e.pointerId||drag?.view!==view||same(p,drag.last))return;
        drag.last=p;
        drag.moved=!same(p,drag.start)&&Math.hypot(e.clientX-drag.x,e.clientY-drag.y)>=4;
        drawSource();
      });
      view.addEventListener('pointerleave',()=>setNote(''));
      view.addEventListener('pointerup',e=>{
        if(!drag||drag.view!==view||drag.pointer!==e.pointerId)return;
        const done=drag;drag=null;
        if(!done.moved)return;
        skipClick=true;
        const p=cursor(e);
        if(!busy&&p)box(done.start,p,done.subtract);else drawSource();
      });
      view.addEventListener('lostpointercapture',e=>{
        if(drag?.pointer===e.pointerId){drag=null;drawSource();}
      });
      view.addEventListener('click',e=>{
        if(skipClick){skipClick=false;return;}
        pick(cursor(e),e);
      });
    }

    function snapshot(){
      return {individual,active,points:copyList(points),at:typed(),focus};
    }
    function remember(){
      if(history.length>=64)history.shift();
      history.push(snapshot());
    }
    function drawSlots(issues=[]){
      const signature=JSON.stringify([points,active,issues,busy,current.map(p=>p.serial)]);
      if(signature===slots.dataset.stamp)return;
      slots.dataset.stamp=signature;
      slots.replaceChildren();
      current.forEach((o,i)=>{
        const b=document.createElement('button'),to=points[i];
        b.type='button';b.dataset.copySlot=i;
        b.className='om-slot';b.disabled=busy;
        b.setAttribute('aria-pressed',String(active===i));
        b.toggleAttribute('data-conflict',!!to&&!!issues[i]);
        b.textContent=(i+1)+' · '+serial(o)+(to?'  ✓':'');
        b.title=groupName(o.id)+' '+serial(o)+' ('+o.col+', '+o.row+') → '+
          (to?'('+to.col+', '+to.row+')':'未选择')+(to&&issues[i]?' · '+issues[i]:'');
        b.setAttribute('aria-label',b.title);
        b.onclick=()=>selectSlot(i);
        slots.append(b);
      });
      const currentSlot=slots.children[active];
      if(currentSlot){
        const box=currentSlot.getBoundingClientRect(),clip=slots.getBoundingClientRect();
        if(box.top<clip.top)slots.scrollTop+=box.top-clip.top;
        if(box.bottom>clip.bottom)slots.scrollTop+=box.bottom-clip.bottom;
      }
    }
    function selectSlot(i){
      if(busy||!individual||!current[i])return;
      active=i;focus=points[i]||current[i];set(points[i]);
      onChange();
    }
    for(const b of bar.querySelectorAll('[data-copy-layout]')){
      b.onclick=()=>{
        const separate=b.dataset.copyLayout==='individual';
        if(busy||b.disabled||individual===separate||current.length<2||!copy()||
           !current.every(o=>canUse(o,true,current.length)))return;
        remember();
        if(separate){
          const start=typed();
          points=valid(map,start)?translated(current,start).map(p=>valid(map,p)?p:null):current.map(()=>null);
          active=Math.max(0,points.findIndex(p=>!p));individual=true;
          focus=points[active]||current[active];set(points[active]);
        }else{
          const chosen=points.findIndex(Boolean);
          const at=chosen<0?null:translated(current,{col:0,row:0})[chosen];
          const origin=at&&{col:points[chosen].col-at.col,row:points[chosen].row-at.row};
          individual=false;points=[];active=0;focus=null;
          set(valid(map,origin)?origin:null);
        }
        onChange();
      };
    }
    q('[data-copy-undo]').onclick=()=>{
      if(busy||!history.length)return;
      const state=history.pop();
      ({individual,active,points,focus}=state);set(state.at);onChange();
    };
    q('[data-copy-clear]').onclick=()=>{
      if(busy)return;
      remember();points=individual?current.map(()=>null):[];active=0;set(null);onChange();
    };
    function translateTo(p,fromLens=false,advance=false){
      if(!copy()||busy||!valid(map,p))return;
      remember();
      if(!fromLens||!focus)focus=p;
      if(individual){
        points[active]=p;
        if(advance&&points.some(v=>!v)){
          let next=(active+1)%current.length;
          while(points[next])next=(next+1)%current.length;
          active=next;
        }
        set(points[active]);
      }else set(p);
      onChange();
    }
    let editingField=null;
    for(const field of [x,y]){
      field.addEventListener('beforeinput',()=>{
        if(!busy&&editingField!==field){remember();editingField=field;}
      });
      field.addEventListener('blur',()=>{editingField=null;});
    }
    function manual(){
      if(busy)return;
      const at=typed();
      if(individual)points[active]=at;
      focus=valid(map,at)?at:focus;
      onChange();
    }
    function translated(sources,origin){
      const minX=Math.min(...sources.map(o=>o.col)),minY=Math.min(...sources.map(o=>o.row));
      return sources.map(o=>({col:origin.col+o.col-minX,row:origin.row+o.row-minY}));
    }
    function shape(){
      if(!individual)return null;
      const missing=points.reduce((n,p)=>n+(!p?1:0),0),next=points.findIndex(p=>!p);
      return {active,focus:focus||current[active],
        points:points.map(p=>p||{col:null,row:null}),
        message:missing?'请为 '+serial(current[next])+' 选择落点 · 还差 '+missing+' 个':''};
    }
    function explicit(){
      if(!individual||!copy())return null;
      if(points.length!==current.length||!points.length||!points.every(p=>valid(map,p)))return [];
      return points.map((p,i)=>({source_serial:current[i].serial,col:p.col,row:p.row}));
    }
    function pan(p){
      if(busy||!valid(map,p))return;
      focus=p;
    }
    function report(issues){
      if(individual)drawSlots(issues);
    }
    function lineFor(o,created){
      const line=document.createElement('div');
      line.textContent=(groupName(o.id)||o.id)+' '+(created?'#'+o.source_serial+' → ':'')+
        serial(o)+'  ('+o.col+', '+o.row+')';
      return line;
    }
    function interrupted(objects,created){
      const heading=document.createElement('div'),lines=document.createElement('div');
      heading.textContent='已确认'+(created?'复制':'删除')+'的对象 · 后续操作已停止';
      lines.append(...objects.map(o=>lineFor(o,created)));
      interruption.replaceChildren(heading,lines);interruption.hidden=false;
    }
    function receipt(objects,created,targets){
      if(!objects.length||!map||plan.hidden)return;
      const doc=document.createDocumentFragment();
      const title=document.createElement('div');
      title.textContent=created?'本次副本':'本次删除';
      const lines=document.createElement('div');
      const matched=[];
      for(const o of objects){
        lines.append(lineFor(o,created));
        if(created){
          const i=rows.findIndex(a=>a.serial===o.serial&&a.id===o.id&&same(a,o));
          if(i!==-1)matched.push(i);
        }
      }
      const originals=created?targets.map(t=>rows.findIndex(o=>o.serial===t.serial&&o.id===t.id&&
        o.address.toLowerCase()===t.address.toLowerCase()&&same(o,t))):[];
      const canRepeat=()=>originals.length>0&&originals.every(i=>i>=0&&shown.includes(i)&&canUse(rows[i],true,originals.length));
      if(canRepeat()){
        const again=document.createElement('button');
        again.className='textbtn';again.type='button';again.dataset.objectRepeatCopy='';
        again.textContent='再次复制原件';
        again.onclick=()=>{
          if(busy||!canRepeat())return;
          checked.clear();originals.forEach(i=>checked.add(i));action.value='copy';onChange();
        };
        title.append(again);
      }
      const canSelect=()=>matched.every(i=>shown.includes(i)&&canUse(rows[i],false,matched.length));
      if(created&&matched.length===objects.length&&canSelect()){
        const select=document.createElement('button');
        select.type='button';select.className='textbtn';select.dataset.objectSelectNew='';
        select.textContent='选中这些副本';
        select.onclick=()=>{
          if(busy||!canSelect())return;
          checked.clear();matched.forEach(i=>checked.add(i));onChange();
        };
        title.append(select);
      }
      doc.append(title,lines);
      summary.replaceChildren(doc);summary.hidden=false;
    }
    const lensFocus=()=>focus;
    const separate=()=>individual;
    return {update,onlyLive,reset,show,manual,translateTo,shape,explicit,report,pan,lensFocus,separate,receipt,interrupted};
  }
  return {mount};
})();

// Scene art is a read-only companion to the catalog. Only request thumbnails
// for cards entering the viewport. The dialog and the map share one cache.
window.CTWSceneGallery=function(palette){
  const watching=new Set();
  let observer,dialog;
  function paint(button,key){
    const pic=palette.scenic(key);
    if(pic&&!pic.icon){
      if(button.dataset.rendered!==key){
        const image=document.createElement('img');
        image.src=pic.src;image.alt='';image.draggable=false;
        button.replaceChildren(image);
        button.dataset.rendered=key;
      }
      return true;
    }
    if(palette.unavailable(key)||pic?.icon){
      button.textContent=button.matches('button')?'—':'未找到对应的场景材质';
      if(button.matches('button')){
        button.title='本地没有可用的场景材质';
        button.disabled=true;
      }
      return true;
    }
    return false;
  }
  function update(){
    for(const card of watching){
      if(!card.isConnected||paint(card,card.dataset.sceneArt)){
        watching.delete(card);observer?.unobserve(card);
      }
    }
    if(dialog?.open){
      const stage=dialog.querySelector('.scene-art-view');
      if(stage.dataset.source)paint(stage,stage.dataset.source);
    }
  }
  function open(button){
    if(dialog?.open)return;
    const key=button.dataset.sceneArt;
    const tower=key==='@object_lighthouse',egg=key==='@object_dragon_egg',gate=key==='@object_portal';
    const fx=['@object_tf_elf_portal','@object_tf_dwarf_portal'].includes(key);
    const d=document.createElement('dialog');
    dialog=d;
    d.className='scene-art-dialog';
    d.setAttribute('aria-labelledby','scene-art-title');
    d.innerHTML='<div class="row-between"><h3 id="scene-art-title"></h3><button type="button" class="textbtn" data-close-art autofocus>关闭</button></div>'+
      '<div class="scene-art-view" role="img"></div>'+
      (tower?'<div class="scene-art-states"><label>外观<select data-art-season><option value="0">森林</option><option value="16">冰雪</option></select></label>'+
       '<label>修复状态<select data-art-stage><option value="0">废墟</option><option value="1">已修底层</option><option value="3">已修底层和中层</option><option value="7" selected>完整 · 未点亮</option><option value="15">已点亮</option></select></label></div>':'')+
      (egg||gate?'<div class="scene-art-states"><label class="scene-art-wide">'+(egg?'龙蛋阶段':'门框状态')+'<select data-art-variant>'+
      (egg?'<option value="@egg_1">完整蛋壳</option><option value="@egg_2">出现裂纹</option><option value="@egg_3">裂纹加深</option>':
       '<option value="@gate_31">完整门框</option><option value="@gate_0">仅底座</option>')+'</select></label></div>':'')+
      '<div class="help"></div>';
    d.querySelector('h3').textContent=button.dataset.artLabel;
    d.querySelector('.help').textContent=tower?'这里仅切换预览。地图上能核对到的灯塔按最近一次存档显示。':
      fx?'使用本机粒子材质示意，实际光效会随时间变化。':'本机游戏材质 · 静态预览';
    const stage=d.querySelector('.scene-art-view');
    function refresh(){
      const region=d.querySelector('[data-art-season]'),build=d.querySelector('[data-art-stage]');
      const variant=d.querySelector('[data-art-variant]');
      const source=tower?'@tower_'+(Number(region.value)+Number(build.value)):(variant?.value||key);
      const choice=[region,build,variant].filter(Boolean).map(s=>s.selectedOptions[0].text);
      stage.setAttribute('aria-label',[button.dataset.artLabel,...choice].join(' · '));
      stage.dataset.source=source;
      delete stage.dataset.rendered;
      stage.textContent='加载中...';
      update();
    }
    d.addEventListener('change',refresh);
    d.querySelector('[data-close-art]').onclick=()=>d.close();
    d.addEventListener('close',()=>{if(dialog===d)dialog=null;d.remove();},{once:true});
    d.addEventListener('click',e=>{
      if(e.target!==d)return;
      const r=d.getBoundingClientRect();
      if(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom)d.close();
    });
    document.body.append(d);d.showModal();refresh();
  }
  function mount(grid){
    observer?.disconnect();watching.clear();
    observer=new IntersectionObserver(entries=>{
      for(const {target:node,isIntersecting} of entries){
        if(!isIntersecting||!node.isConnected)watching.delete(node);
        else watching.add(node);
      }
      update();
    },{rootMargin:'80px 0px'});
    for(const button of grid.querySelectorAll('button[data-scene-art]')){
      button.onclick=()=>open(button);
      observer.observe(button);
    }
  }
  return {mount,update};
};

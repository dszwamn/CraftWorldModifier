// A box narrows the current list only. Copy and removal replace the manual
// selection with explicitly reviewed serials. Only "add" merges old picks.
(() => {
  'use strict';
  window.CTWObjectArea=({detail,map,objects,visible,picks,source,invoke,escape,current,close,apply})=>{
    const {width:w,height:h,tiles}=map,keys=['left','top','right','bottom'];
    const names=['起点 X','起点 Y','终点 X','终点 Y'];
    const field=(key,i)=>'<label>'+names[i]+'<input type="number" step="1" min="0" max="'+
      ((i%2?h:w)-1)+'" placeholder="—" data-area="'+key+'"></label>';
    detail.scrollTop=0;
    detail.innerHTML='<section class="sr-area-panel"><div class="sr-title"><h3>框选对象</h3>'+
      '<div class="sr-compare"><button class="btn soft" data-area="copy" hidden>复制选区…</button>'+
      '<button class="btn soft" data-area="remove" hidden>预览取出</button>'+
      '<button class="btn" data-area="close">返回列表</button></div></div>'+
      '<div class="help">拖动框选或填写坐标。金色为筛选结果，绿色为已勾选，灰色为其他记录。仅核对对象所在格。</div>'+
      '<div class="sr-area-view"><canvas data-area="map" aria-label="对象位置图，可拖动框选或在下方输入坐标"></canvas></div>'+
      '<div class="sr-tools sr-area-box">'+keys.map(field).join('')+'</div>'+
      '<div class="sr-title"><span data-area="total" class="help"></span>'+
      '<div class="sr-compare"><button class="btn soft" data-area="check" disabled>核对范围</button>'+
      '<button class="btn primary" data-area="add" disabled>加入勾选</button></div></div>'+
      '<div data-area="note" role="status"></div><div data-area="rows"></div></section>';
    const panel=detail.querySelector('.sr-area-panel'),el=k=>panel.querySelector('[data-area="'+k+'"]');
    const inputs=keys.map(el),canvas=el('map'),check=el('check'),add=el('add'),note=el('note'),rows=el('rows');
    const copy=el('copy'),remove=el('remove');
    const invalidate=()=>{
      confirmed=null;rows.replaceChildren();copy.hidden=remove.hidden=true;
      add.disabled=true;add.textContent='加入勾选';
    };
    const alive=()=>panel.isConnected&&current();
    const serials=items=>items.map(o=>o.serial);
    const buffer=document.createElement('canvas');
    const unit=Math.max(1,Math.min(10,Math.floor(2560/Math.max(w,h))));
    canvas.width=buffer.width=w*unit;canvas.height=buffer.height=h*unit;
    const ctx=canvas.getContext('2d'),base=buffer.getContext('2d');
    base.fillStyle='#18232b';base.fillRect(0,0,canvas.width,canvas.height);
    const pool=objects.filter(o=>o.on_map);
    for(let i=0;i<tiles.length;i++){
      const [front,inner]=tiles[i];
      if(front===65535&&inner===65535)continue;
      base.fillStyle=front!==65535?'#444f59':'#31404c';
      base.fillRect(i%w*unit,Math.floor(i/w)*unit,unit,unit);
    }
    for(const o of pool){
      base.fillStyle=picks.has(o.serial)?'#70e0b4':visible.has(o.serial)?'#ffca69':'#8693a1';
      base.strokeStyle='#09141a';base.lineWidth=Math.max(1,unit*.32);
      base.beginPath();base.arc((o.col+.5)*unit,(o.row+.5)*unit,unit*1.08,0,Math.PI*2);
      base.stroke();base.fill();
    }
    let epoch=0,confirmed=null,drag=null;
    const bounds=()=>{
      const a=inputs.map(input=>input.valueAsNumber);
      if(!a.every((v,i)=>Number.isSafeInteger(v)&&v>=0&&v<(i%2?h:w)))return null;
      return {left:Math.min(a[0],a[2]),top:Math.min(a[1],a[3]),right:Math.max(a[0],a[2]),bottom:Math.max(a[1],a[3])};
    };
    const equal=(a,b)=>a&&b&&keys.every(k=>a[k]===b[k]);
    const region=a=>{
      const inside=a?pool.filter(o=>o.col>=a.left&&o.col<=a.right&&o.row>=a.top&&o.row<=a.bottom):[];
      return {inside,items:inside.filter(o=>visible.has(o.serial))};
    };
    function refresh(){
      epoch++;invalidate();
      const area=bounds(),{inside,items}=region(area);
      check.disabled=!!drag||!items.length||items.length>512;
      el('total').textContent=area?'区内 '+inside.length+' 条 · 符合筛选 '+items.length+' 条':w+' × '+h+' 格';
      note.textContent=!area?'请在地图内选取起点和终点。':!items.length?'此范围没有符合当前筛选的记录。':
        items.length>512?'最多核对 512 条，请缩小范围或先筛选。':'核对后可加入勾选。不会自动取出对象或清空方块。';
      ctx.drawImage(buffer,0,0);
      if(!area)return;
      const rect=[area.left*unit,area.top*unit,(area.right-area.left+1)*unit,(area.bottom-area.top+1)*unit];
      ctx.fillStyle='rgba(255,196,98,.14)';ctx.fillRect(...rect);
      ctx.strokeStyle='#ffe1a5';ctx.lineWidth=Math.max(1,.5*unit);ctx.strokeRect(...rect);
    }
    const point=e=>{
      const a=canvas.getBoundingClientRect();
      const cell=(v,n)=>Math.min(n-1,Math.max(0,Math.floor(v*n)));
      return [cell((e.clientX-a.left)/a.width,w),cell((e.clientY-a.top)/a.height,h)];
    };
    function move(e,end=false){
      if(!drag||drag.id!==e.pointerId)return;
      const values=[...drag.origin,...point(e)];
      inputs.forEach((n,i)=>n.value=values[i]);
      if(end)drag=null;
      refresh();
    }
    canvas.onpointerdown=e=>{
      if(e.button!==0||drag||!alive())return;
      e.preventDefault();canvas.setPointerCapture(e.pointerId);
      drag={id:e.pointerId,origin:point(e)};move(e);
    };
    canvas.onpointermove=e=>move(e);
    canvas.onpointerup=e=>move(e,true);
    canvas.onpointercancel=canvas.onlostpointercapture=e=>{
      if(drag?.id!==e.pointerId)return;
      drag=null;inputs.forEach(n=>n.value='');refresh();
    };
    for(const input of inputs)input.oninput=refresh;
    el('close').onclick=()=>{if(alive())close();};
    const reason={moving:'移动对象',shared:'同格多对象',overlap:'登记重叠',protected:'记录受保护',ready:'可选'};
    function verify(r,area,items,total){
      const fail=()=>{throw Error('核对结果与当前存档或选区不一致，请重新读取。');};
      const held=r?.protected;
      if(r?.ok!==true||r.live!==false||r.read_only!==true||r.executed!==false||r.can_delete!==false||
         r.ownership_confirmed!==false||r.source_sha256!==source.sha256||r.captured_ms!==source.modified_ms||
         r.width!==w||r.height!==h||r.inside!==total||!equal(r.area,area)||!held||Array.isArray(held)||
         typeof held!=='object'||!Array.isArray(r.rows)||r.rows.length!==items.length)fail();
      const next=[],lines=[];
      let blocked=0;
      for(const [i,o] of items.entries()){
        const row=r.rows[i],why=held[o.serial];
        if(why!==undefined){
          if(typeof why!=='string'||!why.trim()||why.length>256)fail();
          blocked++;
        }
        const code=o.moving?'moving':o.at_cell>1?'shared':o.rooms.length>1?'overlap':why?'protected':'ready';
        if(!Array.isArray(row)||row.length!==2||row[0]!==o.serial||row[1]!==code||why&&code!=='protected')fail();
        const ready=code==='ready';
        const box=ready?'<input type="checkbox" data-area-pick="'+o.serial+'" checked>':'';
        if(ready)next.push(o.serial);
        const status=ready&&picks.has(o.serial)?'已在列表勾选':why||reason[code];
        lines.push('<div><label>'+box+escape(o.name)+' · #'+o.serial+'　('+o.col+', '+o.row+')</label>'+
          '<span class="'+(code==='ready'?'':'gold')+'">'+escape(status)+'</span></div>');
      }
      if(Object.keys(held).length!==blocked)fail();
      rows.innerHTML=lines.join('');
      return next;
    }
    function selected(){
      if(!confirmed||!equal(bounds(),confirmed.area))return [];
      const choices=rows.querySelectorAll('[data-area-pick]');
      if(choices.length!==confirmed.ids.length||confirmed.ids.some((id,i)=>String(id)!==choices[i].dataset.areaPick))return [];
      return confirmed.ids.filter((id,i)=>choices[i].checked);
    }
    function controls(){
      if(!confirmed)return;
      const ids=selected(),extra=ids.filter(id=>!picks.has(id)),excluded=picks.size+extra.length-ids.length;
      const fits=picks.size+extra.length<=512;
      add.disabled=!fits||!extra.length;
      add.textContent=extra.length?'加入勾选 '+extra.length+' 项':'加入勾选';
      copy.hidden=remove.hidden=!confirmed.ids.length;
      copy.disabled=remove.disabled=!ids.length;
      note.textContent='本次选中 '+ids.length+' 条，区内保留 '+(confirmed.inside-ids.length)+' 条。'+
        (excluded?'复制或取出会替换列表勾选，另有 '+excluded+' 条不参与。':'复制或取出只用本次勾选。')+
        (!fits?'合并后超过 512 条，无法追加。':'');
    }
    rows.onchange=controls;
    check.onclick=async()=>{
      if(!alive()||check.disabled||drag)return;
      const area=bounds(),{inside,items}=region(area),token=++epoch;
      if(!area||!items.length||items.length>512)return refresh();
      invalidate();check.disabled=true;
      note.textContent='正在复读原档、核对占用和记录关联…';
      const valid=()=>alive()&&token===epoch&&equal(bounds(),area);
      try{
        const r=await invoke('review_saved_object_area',{source,area,visible:serials(items)});
        if(!valid())return;
        const ids=verify(r,area,items,inside.length);
        confirmed={area,ids,inside:inside.length};
        controls();
      }catch(e){if(valid())note.textContent=String(e?.message||e);}
      finally{if(valid())check.disabled=false;}
    };
    for(const [button,action] of [[add,'add'],[copy,'copy'],[remove,'remove']])button.onclick=()=>{
      if(!alive()||button.disabled||button.hidden||drag)return;
      const ids=selected().filter(id=>action!=='add'||!picks.has(id));
      if(!ids.length||action==='add'&&picks.size+ids.length>512)return;
      apply(ids,action);
    };
    refresh();
  };
})();

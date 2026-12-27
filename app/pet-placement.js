// Read-only map picker. Choosing a cell never submits a spawn request.
(() => {
  'use strict';
  const reason = {
    '@':'这里靠近生物、居民或主门', '-':'脚下不是稳定干燥的地面', '?':'这里尚未探索', '#':'这里有方块或物件', '~':'这里有积水', '.':'脚下没有确认可站立的地面',
    '^':'头顶需要一格干燥的空位', '!':'这里太靠近地图边缘', '+':'地形合适，请留意附近敌人'
  };
  const colors = {'@':'#627580','-':'#394650','?':'#10161c','#':'#87694f','~':'#378cbe','.':'#243542','^':'#30434f','!':'#151e25','+':'#70e3af'};
  function mount(host, map, gate, target, onChoose, options={}) {
    const animal=options.animal===true;
    const {width:w,height:h,terrain,available}=map;
    if (!Number.isInteger(w) || !Number.isInteger(h) || w<1 || h<1 || w*h>200000 ||
        typeof terrain!=='string' || terrain.length!==w*h || /[^?#~.^!+@-]/.test(terrain)) {
      throw Error('地图数据不完整，请重新选点');
    }
    host.innerHTML=`
      <div class="pet-map-toolbar">
        <div class="pet-map-legend"><span>${animal?'候选地面':'可选地面'} <b>${Number(available)}</b></span>${gate?'<span>主传送门</span>':''}</div>
        <div class="pet-map-zoom"><button class="btn small" type="button" data-zoom="out" aria-label="缩小">−</button>
          <button class="btn small" type="button" data-zoom="reset">全图</button>
          <button class="btn small" type="button" data-zoom="in" aria-label="放大">＋</button></div>
      </div>
      <canvas id="pet-map-canvas" aria-label="选择${animal?'生物':'宠物'}出生点，也可在下方输入地图坐标"></canvas>
      <div class="pet-map-toolbar pet-map-help"><span>点击绿色格选点，滚轮缩放，拖动平移</span><span id="pet-map-hover"></span></div>
      <div class="pet-map-footer">
        <label>X <input id="pet-point-x" type="number" min="0" max="${w-1}" step="1" placeholder="0–${w-1}"></label>
        <label>Y <input id="pet-point-y" type="number" min="0" max="${h-1}" step="1" placeholder="0–${h-1}"></label>
        <span id="pet-point-feedback" role="status"></span>
        <button type="button" class="btn" data-action="close-dialog">取消</button>
        <button type="button" class="btn primary" id="pet-point-use" disabled>使用此位置</button>
      </div>`;
    const q=id=>host.querySelector('#'+id);
    const canvas=q('pet-map-canvas'), ctx=canvas.getContext('2d');
    const inputX=q('pet-point-x'), inputY=q('pet-point-y'), use=q('pet-point-use');
    const image=document.createElement('canvas');
    image.width=w; image.height=h;
    const terrainCtx=image.getContext('2d');
    for (let i=0; i<terrain.length; ++i) {
      terrainCtx.fillStyle=colors[terrain[i]];
      terrainCtx.fillRect(i%w,Math.floor(i/w),1,1);
    }
    const ratio=Math.min(2,window.devicePixelRatio||1);
    const cw=canvas.clientWidth, ch=canvas.clientHeight;
    canvas.width=Math.round(cw*ratio); canvas.height=Math.round(ch*ratio);
    ctx.scale(ratio,ratio);
    ctx.imageSmoothingEnabled=false;
    const fit=Math.min(cw/w,ch/h);
    const clamp=(v,lo,hi)=>Math.max(lo,Math.min(hi,v));
    const valid=(x,y)=>Number.isInteger(x)&&Number.isInteger(y)&&x>=0&&x<w&&y>=0&&y<h;
    const at=(x,y)=>valid(x,y) ? terrain[y*w+x] : null;
    const read=()=>({col:inputX.valueAsNumber,row:inputY.valueAsNumber});
    // Number inputs also expose an empty value for unfinished text such as '-'.
    const useGate=()=>[inputX,inputY].every(el=>el.value==='' && !el.validity.badInput);
    const cursor=event=>{
      const box=canvas.getBoundingClientRect();
      return [(event.clientX-box.left)*cw/box.width,(event.clientY-box.top)*ch/box.height];
    };
    let scale=fit,left=0,top=0,drag=null,panned=false;
    const grid=([x,y])=>[Math.floor((x-left)/scale),Math.floor((y-top)/scale)];
    const limitPan=(offset,full,space)=>full<=space ? (space-full)/2 : clamp(offset,space-full,0);
    function marker(cell,color,label) {
      if (!cell || !valid(cell.col,cell.row)) return;
      const x=left+(cell.col+.5)*scale,y=top+(cell.row+.5)*scale;
      if (x<0||x>cw||y<0||y>ch) return;
      const r=Math.max(5,scale*.62);
      ctx.beginPath();ctx.arc(x,y,r,0,2*Math.PI);
      ctx.strokeStyle='#10161c';ctx.lineWidth=4;ctx.stroke();
      ctx.strokeStyle=color;ctx.lineWidth=2;ctx.stroke();
      const width=ctx.measureText(label).width+14;
      const tx=clamp(x-width/2,2,cw-width-2),ty=y<r+26?y+r+4:y-r-24;
      ctx.fillStyle='#10161c';ctx.fillRect(tx,ty,width,20);
      ctx.fillStyle=color;ctx.fillText(label,tx+7,ty+14);
    }
    function draw() {
      left=limitPan(left,w*scale,cw); top=limitPan(top,h*scale,ch);
      ctx.fillStyle='#111a21';ctx.fillRect(0,0,cw,ch);
      ctx.drawImage(image,left,top,w*scale,h*scale);
      if(scale>=12){
        ctx.lineWidth=1;ctx.strokeStyle='#0b141c60';ctx.beginPath();
        for(let i=0;i<=w;i++){const x=left+i*scale;ctx.moveTo(x,top);ctx.lineTo(x,top+h*scale);}
        for(let i=0;i<=h;i++){const y=top+i*scale;ctx.moveTo(left,y);ctx.lineTo(left+w*scale,y);}
        ctx.stroke();
      }
      ctx.font='12px "Microsoft YaHei",sans-serif';
      marker(gate,'#f0be72','主门');
      const cell=read();
      marker(cell,use.disabled?'#f7a297':'#f6fffc',cell.col+', '+cell.row);
      host.querySelector('[data-zoom="in"]').disabled=scale>=Math.max(fit,32);
      host.querySelector('[data-zoom="out"]').disabled=scale<=fit;
    }
    function update(center) {
      options.changed?.();
      const {col,row}=read(), state=at(col,row), message=q('pet-point-feedback');
      const main=useGate();
      use.disabled=main ? animal||gate?.explored!==true : state!=='+';
      use.textContent=animal ? '核对落点' : main ? '使用主门' : '使用此位置';
      message.dataset.valid=String(!use.disabled);
      if (main) {
        message.textContent=animal ? '请单击地图或填写 X 和 Y' : use.disabled ? '主门位置未确认，请刷新' : '坐标留空，默认从主传送门生成';
      } else if (state) {
        message.textContent=reason[state];
      } else {
        message.textContent=inputX.validity.badInput || inputY.validity.badInput ? '请输入整数坐标'
          : !inputX.value || !inputY.value ? (animal ? '请同时填写 X 和 Y' : '请同时填写 X 和 Y，或全部留空') : '请输入地图范围内的整数';
      }
      if (center && state) {
        left=cw/2-(col+.5)*scale;
        top=ch/2-(row+.5)*scale;
      }
      draw();
    }
    function zoom(next,x=cw/2,y=ch/2) {
      const size=clamp(next,fit,Math.max(fit,32));
      left=x-(x-left)*size/scale;
      top=y-(y-top)*size/scale;
      scale=size;draw();
    }
    for(const button of host.querySelectorAll('[data-zoom]')) {
      button.onclick=()=>zoom(button.dataset.zoom==='reset'? fit : scale*(button.dataset.zoom==='in'?2:.5));
    }
    canvas.addEventListener('wheel',e=>{
      e.preventDefault();zoom(scale*(e.deltaY<0?1.4:1/1.4),...cursor(e));
    },{passive:false});
    canvas.onpointerdown=e=>{
      if (e.button!==0 || drag) return;
      const [x,y]=cursor(e);
      panned=false;
      drag={x,y,left,top,id:e.pointerId};
      canvas.setPointerCapture(e.pointerId);
    };
    canvas.onpointermove=e=>{
      const [x,y]=cursor(e);
      if (drag && drag.id===e.pointerId) {
        if(Math.hypot(x-drag.x,y-drag.y)>3) panned=true;
        if(panned){left=drag.left+x-drag.x;top=drag.top+y-drag.y;draw();}
      }
      const [col,row]=grid([x,y]), state=at(col,row);
      q('pet-map-hover').textContent=state ? col+', '+row+' · '+reason[state] : '';
    };
    canvas.onclick=e=>{
      if(panned) return;
      const [x,y]=grid(cursor(e));
      if (!valid(x,y)) return;
      inputX.value=x;inputY.value=y;
      update(false);
    };
    canvas.onlostpointercapture=canvas.onpointercancel=canvas.onpointerup=()=>{drag=null;};
    canvas.onpointerleave=()=>{q('pet-map-hover').textContent='';};
    inputX.oninput=inputY.oninput=()=>update(true);
    use.onclick=()=>{
      if(useGate()) {
        if(!animal && gate?.explored===true) onChoose(null);
        return;
      }
      const point=read();
      if(at(point.col,point.row)==='+') onChoose(point);
    };
    if(target) {inputX.value=target.col; inputY.value=target.row;}
    update(false);
  }
  window.CTWPetPlacement=Object.freeze({mount});
})();

// Membuat icon.ico: pil notch hitam di atas satu warna.
const z=require('zlib'),fs=require('fs'),S=256,b=Buffer.alloc((S*4+1)*S);
const rr=(x,y,cx,cy,hw,hh,r)=>{const a=Math.max(Math.abs(x-cx)-hw+r,0),c=Math.max(Math.abs(y-cy)-hh+r,0);return Math.hypot(a,c)-r};
for(let y=0;y<S;y++)for(let x=0;x<S;x++){let c=[74,78,88];
 if(rr(x,y,128,128,92,38,38)<0)c=[16,16,20];
 if(Math.hypot(x-76,y-128)<18)c=[255,255,255];
 [[150,14],[168,26],[186,18]].forEach(([q,h])=>{if(Math.abs(x-q)<6&&Math.abs(y-128)<h)c=[255,255,255]});
 const a=Math.min(1,Math.max(0,.5-rr(x,y,128,128,126,126,58))),o=y*(S*4+1)+1+x*4;
 b[o]=c[0];b[o+1]=c[1];b[o+2]=c[2];b[o+3]=a*255}
const ch=(n,d)=>{const l=Buffer.alloc(4);l.writeUInt32BE(d.length);const q=Buffer.concat([Buffer.from(n),d]),k=Buffer.alloc(4);k.writeUInt32BE(z.crc32(q));return Buffer.concat([l,q,k])};
const h=Buffer.alloc(13);h.writeUInt32BE(S,0);h.writeUInt32BE(S,4);h[8]=8;h[9]=6;
const png=Buffer.concat([Buffer.from([137,80,78,71,13,10,26,10]),ch('IHDR',h),ch('IDAT',z.deflateSync(b)),ch('IEND',Buffer.alloc(0))]);
const i=Buffer.alloc(22);i.writeUInt16LE(1,2);i.writeUInt16LE(1,4);i.writeUInt16LE(1,10);i.writeUInt16LE(32,12);i.writeUInt32LE(png.length,14);i.writeUInt32LE(22,18);
fs.writeFileSync(__dirname+'/icon.ico',Buffer.concat([i,png]));

# Fabrique une bibliotheque de demonstration fictive : python tests/demo.py ffmpeg.exe dossier
import sys,os,math,random,subprocess,struct,wave,colorsys
from concurrent.futures import ThreadPoolExecutor
from PIL import Image,ImageDraw,ImageFilter
ff,out=sys.argv[1],sys.argv[2]
random.seed(36)
A=[("Les Marées Hautes","Phare Ouest","Pop",2019),("Les Marées Hautes","Sel et Lumière","Pop",2022),("Nova Kestrel","Orbit Garden","Électronique",2021),("Nova Kestrel","Low Sun","Électronique",2024),("Trio Bleu Nuit","Rue des Ombres","Jazz",2016),("Ada Lindqvist","Snow Atlas","Classique",2018),("Vieux Métro","Dernière Rame","Rock",2008),("Vieux Métro","Quai Nord","Rock",2011),("Soleil Rouillé","Désert Mécanique","Rock",2015),("Mina Okoro","Goldline","Soul",2023),("Quartet Alizé","Vents Contraires","Jazz",2020),("Paper Lanterns","Slow Rivers","Folk",2017)]
W="Départ,Ligne claire,Horizon,Minuit passé,Les heures douces,Retour,Marée,Signal,Lueur,Sans escale,Poussière,Tournesol,Vertige,Échos,Rivage,Carrousel".split(",")
jobs=[]
for k,(ar,al,g,y) in enumerate(A):
    d=os.path.join(out,ar,al); os.makedirs(d,exist_ok=True)
    h=k/len(A); S=600; im=Image.new("RGB",(S,S)); px=im.load()
    c1=[int(255*v) for v in colorsys.hsv_to_rgb(h,.65,.85)]; c2=[int(255*v) for v in colorsys.hsv_to_rgb((h+.16)%1,.8,.32)]
    for yy in range(S):
        t=yy/S; row=tuple(int(a+(b-a)*t) for a,b in zip(c1,c2))
        for x in range(S): px[x,yy]=row
    dr=ImageDraw.Draw(im,"RGBA")
    for i in range(7):
        r=random.randint(40,200);x=random.randint(0,S);z=random.randint(0,S);col=tuple(int(255*v) for v in colorsys.hsv_to_rgb((h+random.random()*.3)%1,.6,1))+(90,)
        (dr.ellipse if k%2 else dr.rectangle)((x-r,z-r,x+r,z+r),fill=col)
    cov=os.path.join(d,"cover.jpg"); im.save(cov,quality=88)
    for n in range(1,6): jobs.append((k,ar,al,g,y,n,W[(k*5+n)%len(W)],d,cov))
def mk(j):
    k,ar,al,g,y,n,ti,d,cov=j; r=22050; T=24+n*3; bpm=80+k*8; b=60/bpm; f0=110*2**((k*5+n)%12/12)
    w=os.path.join(d,"t%d.wav"%n); buf=bytearray()
    for i in range(r*T):
        t=i/r; p=(t%b)/b; kick=math.sin(2*math.pi*(50+60*math.exp(-p*18))*(t%b))*math.exp(-p*7)
        f=f0*[1,1.25,1.5,2][int(t/b)%4]; s=.45*kick+.18*math.sin(2*math.pi*f*t)+.12*math.sin(4*math.pi*f*t)*math.exp(-p*3)+.05*math.sin(2*math.pi*f*6*t)*math.exp(-p*9)
        buf+=struct.pack("<h",int(max(-1,min(1,s))*24000))
    with wave.open(w,"wb") as o: o.setparams((1,2,r,0,"NONE","")); o.writeframes(buf)
    ext="flac" if k%4!=3 else "mp3"; dst=os.path.join(d,f"{n:02d} - {ti}.{ext}")
    subprocess.run([ff,"-y","-loglevel","error","-i",w,"-ac","2","-ar","44100","-metadata",f"title={ti}","-metadata",f"artist={ar}","-metadata",f"album={al}","-metadata",f"genre={g}","-metadata",f"date={y}","-metadata",f"track={n}",dst],check=True); os.remove(w)
    if n==1: open(dst.rsplit(".",1)[0]+".lrc","w",encoding="utf8").write("".join(f"[00:{i*3:02d}.00]{l}\n" for i,l in enumerate(["La ville s'éveille doucement","Le phare tourne encore un peu","Trois pas de danse sur le quai","Et la lumière change de main","On garde le cap vers le large","Jusqu'au dernier refrain"])))
if __name__=="__main__":
    from multiprocessing import Pool
    with Pool(8) as p: p.map(mk,jobs)
    print(len(jobs))

import subprocess,sys
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
from fontTools import subset
def inst(src,dst,axes):
    f=TTFont(src); f=instancer.instantiateVariableFont(f,axes); f.save(dst)
def sub(src,dst,unis,feats='*',extra=()):
    o=subset.Options(); o.layout_features=['*'] if feats=='*' else feats.split(',')
    o.glyph_names=False; o.notdef_outline=True; o.name_IDs=['*']; o.drop_tables+=['DSIG']
    f=TTFont(src); s=subset.Subsetter(o); s.populate(unicodes=unis); s.subset(f); f.save(dst)
def rng(*r):
    u=[]
    for a,b in r: u+=range(a,b+1)
    return u
inst('arabic.ttf','a_i.ttf',{'wght':400,'wdth':100})
inst('hebrew.ttf','h_i.ttf',{'wght':400,'wdth':100})
inst('deva.ttf','d_i.ttf',{'wght':400,'wdth':100})
inst('thai.ttf','t_i.ttf',{'wght':400,'wdth':100})
inst('sc.ttf','s_i.ttf',{'wght':400})
sub('a_i.ttf','out/arabic.ttf',rng((0x20,0x7e),(0x600,0x6ff),(0x200c,0x200f),(0xfb50,0xfdff),(0xfe70,0xfefc)))
sub('h_i.ttf','out/hebrew.ttf',rng((0x20,0x7e),(0x590,0x5ff),(0xfb1d,0xfb4f)))
sub('d_i.ttf','out/deva.ttf',rng((0x20,0x7e),(0x900,0x97f),(0x200c,0x200d),(0xa0,0xa0)))
sub('t_i.ttf','out/thai.ttf',rng((0x20,0x7e),(0xe01,0xe5b)))
txt="你好世界我们的中文汉字测试文本天地人大小上下左右东西南北春夏秋冬山水火木金土日月星云风雨雪花鸟鱼马牛羊猫狗米饭面包茶酒书学校老师学生朋友家国爱情时间今天明天昨天什么为什么怎么这那里谁多少几个一二三四五六七八九十百千万年月日时分秒现在过去未来可以不会没有是的了在有和就也都要说看想走吃喝睡工作开始结束快慢高低长短新旧好坏美丽，。！？、：；“”（）《》日本語のテストひらがなカタカナ"
u=sorted(set(ord(c) for c in txt)|set(range(0x20,0x7f)))
print('cjk chars',len(u))
sub('s_i.ttf','out/cjk.ttf',u)
eu=[0x1f600,0x1f602,0x1f60d,0x2764,0xfe0f,0x200d,0x1f44d,0x1f468,0x1f469,0x1f467,0x1f1fb,0x1f1f3,0x1f3f3,0x1f308,0x1f525,0x2b50,0x263a,0x1f44b,0x1f3fd]
sub('emoji-colrv1.ttf','out/emoji-colrv1.ttf',eu)
sub('emoji-cbdt.ttf','out/emoji-cbdt.ttf',eu)

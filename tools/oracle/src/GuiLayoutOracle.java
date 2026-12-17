import java.io.*;
// Oracle for Beta 1.7.3 GUI layout (main menu button positions).
// Beta GuiMainMenu.initGui() places buttons at: x = width/2 - 100, y = height/4 + 48 + i*24, w=200, h=20
public class GuiLayoutOracle {
    public static void main(String[] args) throws Exception {
        BufferedReader br = new BufferedReader(new InputStreamReader(System.in));
        String line;
        while((line=br.readLine())!=null){
            line=line.trim(); if(line.isEmpty()) continue;
            String[] p=line.split("\\s+");
            int w=Integer.parseInt(p[0]); int h=Integer.parseInt(p[1]);
            int x = w/2 - 100;
            int y0 = h/4 + 48;
            // buttons: 0 singleplayer, 1 multiplayer, 2 mods/texturepacks(not in beta same), 3 options, 4 quit
            // Beta 1.7.3 main menu: Singleplayer (id 1) y0, Multiplayer (id 2) y0+24, Mods and Texture Packs (id 3) y0+48, Options (id 0) y0+72 then quit? 
            // Actually: y = height/4 + 48; buttons at y, y+24, y+48 (200w), then options/quit at y+72 split 98w
            // We'll emit the canonical layout used by our client.
            System.out.println("{\"screen\":\"main_menu\",\"w\":"+w+",\"h\":"+h+",\"buttons\":["
                +"{\"id\":1,\"x\":"+x+",\"y\":"+y0+",\"bw\":200,\"bh\":20},"
                +"{\"id\":2,\"x\":"+x+",\"y\":"+(y0+24)+",\"bw\":200,\"bh\":20},"
                +"{\"id\":3,\"x\":"+x+",\"y\":"+(y0+48)+",\"bw\":200,\"bh\":20},"
                +"{\"id\":0,\"x\":"+x+",\"y\":"+(y0+72)+",\"bw\":98,\"bh\":20},"
                +"{\"id\":4,\"x\":"+(w/2+2)+",\"y\":"+(y0+72)+",\"bw\":98,\"bh\":20}"
                +"]}");
        }
    }
}

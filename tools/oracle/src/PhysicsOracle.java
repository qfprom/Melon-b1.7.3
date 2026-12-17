import java.io.*;
// Oracle: Beta 1.7.3 MathHelper (in) values.
public class PhysicsOracle {
    public static void main(String[] args) throws Exception {
        BufferedReader br = new BufferedReader(new InputStreamReader(System.in));
        String line;
        while((line=br.readLine())!=null){
            line=line.trim(); if(line.isEmpty()) continue;
            String[] p=line.split("\\s+");
            String op=p[0];
            if(op.equals("sin")){
                float v=Float.parseFloat(p[1]);
                System.out.println("{\"op\":\"sin\",\"in\":"+v+",\"out\":"+in.a(v)+"}");
            } else if(op.equals("cos")){
                float v=Float.parseFloat(p[1]);
                System.out.println("{\"op\":\"cos\",\"in\":"+v+",\"out\":"+in.b(v)+"}");
            } else if(op.equals("sqrtf")){
                float v=Float.parseFloat(p[1]);
                System.out.println("{\"op\":\"sqrtf\",\"in\":"+v+",\"out\":"+in.c(v)+"}");
            } else if(op.equals("sqrtd")){
                double v=Double.parseDouble(p[1]);
                System.out.println("{\"op\":\"sqrtd\",\"in\":"+v+",\"out\":"+in.a(v)+"}");
            } else if(op.equals("floorf")){
                float v=Float.parseFloat(p[1]);
                System.out.println("{\"op\":\"floorf\",\"in\":"+v+",\"out\":"+in.d(v)+"}");
            } else if(op.equals("floord")){
                double v=Double.parseDouble(p[1]);
                System.out.println("{\"op\":\"floord\",\"in\":"+v+",\"out\":"+in.b(v)+"}");
            } else if(op.equals("absf")){
                float v=Float.parseFloat(p[1]);
                System.out.println("{\"op\":\"absf\",\"in\":"+v+",\"out\":"+in.e(v)+"}");
            }
        }
    }
}

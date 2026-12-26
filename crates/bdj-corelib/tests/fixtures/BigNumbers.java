package fix;

import java.math.BigDecimal;
import java.math.BigInteger;
import java.util.Random;

public class BigNumbers {
    private static final String[] INTEGERS = {
        "0", "1", "-1", "2", "7", "-10", "127", "128", "-128", "-129", "255", "65536", "2147483648", "-2147483649",
        "9223372036854775807", "-9223372036854775808", "18446744073709551616", "-18446744073709551617",
        "123456789012345678901234567890", "-98765432109876543210987654321098765432109876543210",
        "340282366920938463463374607431768211297", "179769313486231580793728971405303415079934132710037826936173",
    };

    private static final String[] DECIMALS = {
        "0", "0.00", "0E+3", "0E-9", "1", "-1.0", "3", "-7.5", "2.50", "0.125", "1E+3", "-12.345E-5", "99.995", "0.0000001",
        "123456789.987654321", "-1E-12", "1.2300E+20", "33333333333333333333.3", "6.02E23",
    };

    /** Appends a result, or the class of the exception it ended in. */
    private static void add(StringBuffer out, Fix.Step step) {
        String s = Fix.thrown(step);
        out.append(s.startsWith("returned ") ? s.substring(9) : s.substring(s.lastIndexOf('.') + 1)).append(' ');
    }

    private static String pairs(int operation) {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < INTEGERS.length; i += 2) {
            BigInteger a = new BigInteger(INTEGERS[i]);
            for (int j = 0; j < INTEGERS.length; j += j % 3 + 1) {
                BigInteger b = new BigInteger(INTEGERS[j]);
                add(out, new Fix.Step() {
                    public Object run() {
                        switch (operation) {
                            case 0: return a.add(b);
                            case 1: return a.subtract(b);
                            case 2: return a.multiply(b);
                            case 3: return a.divide(b);
                            case 4: return a.remainder(b);
                            case 5: return a.mod(b);
                            case 6: return a.gcd(b);
                            case 7: return a.and(b).toString(16) + "," + a.or(b).toString(36);
                            case 8: return a.xor(b) + "," + a.andNot(b);
                            case 9: return a.modInverse(b);
                            case 10: return a.compareTo(b) + "," + a.equals(b) + "," + a.max(b).equals(a.min(b));
                            default: return a.divideAndRemainder(b)[1];
                        }
                    }
                });
            }
        }
        // A digest of the long table; the first rows show what a mismatch looks like.
        return out.substring(0, Math.min(out.length(), 1500)) + "|" + out.toString().hashCode();
    }

    static String sums() {
        return pairs(0) + pairs(1);
    }

    static String products() {
        return pairs(2) + pairs(3) + pairs(4) + pairs(5) + pairs(11);
    }

    static String divisors() {
        return pairs(6) + pairs(9);
    }

    static String logic() {
        return pairs(7) + pairs(8);
    }

    static String comparing() {
        return pairs(10);
    }

    static String integerFacts() {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < INTEGERS.length; i++) {
            BigInteger a = new BigInteger(INTEGERS[i]);
            out.append(Fix.of(a.hashCode(), a.bitLength(), a.bitCount(), a.getLowestSetBit(), a.signum(), a.abs(), a.negate(),
                    a.not(), a.intValue(), a.longValue(), a.byteValue(), a.doubleValue(), a.floatValue(), a.toString(2),
                    a.toString(99), Fix.bytes(a.toByteArray()), a.testBit(0), a.testBit(500), a.setBit(70), a.clearBit(3),
                    a.flipBit(7), a.shiftLeft(13), a.shiftRight(13), a.shiftLeft(-3), a.shiftRight(400), a.pow(5), a.pow(0),
                    a.isProbablePrime(30))).append(';');
        }
        return out.toString();
    }

    static String modularPowers() {
        String[][] cases = {
            {"4", "13", "497"}, {"-4", "13", "497"}, {"3", "-1", "11"}, {"2", "-1", "4"}, {"5", "0", "1"}, {"0", "0", "7"},
            {"2", "10", "1000"}, {"3", "200", "65536"}, {"7", "5", "0"}, {"7", "5", "-3"},
            {INTEGERS[18], INTEGERS[21], INTEGERS[20]}, {INTEGERS[19], INTEGERS[18], INTEGERS[21]},
        };
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < cases.length; i++) {
            String[] c = cases[i];
            add(out, new Fix.Step() {
                public Object run() {
                    return new BigInteger(c[0]).modPow(new BigInteger(c[1]), new BigInteger(c[2]));
                }
            });
        }
        return out.toString();
    }

    static String integerTexts() {
        String[] texts = {"+5", "-0", "007", "", "-", "+-1", "--1", "1_0", " 1", "1a", "0x1", "zZ"};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < texts.length; i++) {
            String text = texts[i];
            for (int radix = 10; radix <= 37; radix += 26 - (radix - 10) * 25 / 26) {
                int in = radix;
                add(out, new Fix.Step() {
                    public Object run() {
                        return new BigInteger(text, in);
                    }
                });
            }
        }
        return out.append(new BigInteger(new byte[] {-1, -1, 5})).append(' ').append(new BigInteger(-1, new byte[] {0, -1, 5}))
                .append(' ').append(new BigInteger(0, new byte[2])).toString();
    }

    static String randomIntegers() {
        BigInteger sized = new BigInteger(75, new Random(9));
        BigInteger prime = BigInteger.probablePrime(96, new Random(3));
        return Fix.of(sized, new BigInteger(0, new Random()), prime.bitLength(), prime.isProbablePrime(50),
                new BigInteger("1000000000").nextProbablePrime(), new BigInteger("561").isProbablePrime(20),
                new BigInteger("3215031751").isProbablePrime(20), new BigInteger("2").nextProbablePrime(),
                new BigInteger(2, 10, new Random(1)).bitLength());
    }

    private static String decimalPairs(int operation) {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < DECIMALS.length; i++) {
            BigDecimal a = new BigDecimal(DECIMALS[i]);
            for (int j = i % 2; j < DECIMALS.length; j += 2) {
                BigDecimal b = new BigDecimal(DECIMALS[j]);
                add(out, new Fix.Step() {
                    public Object run() {
                        switch (operation) {
                            case 0: return a.add(b) + "," + a.subtract(b) + "," + a.multiply(b);
                            case 1: return a.divide(b);
                            case 2: return a.divideToIntegralValue(b) + "," + a.remainder(b);
                            default: return a.compareTo(b) + "," + a.equals(b) + "," + a.min(b) + "," + a.max(b);
                        }
                    }
                });
            }
        }
        return out.toString();
    }

    static String decimalSums() {
        return decimalPairs(0);
    }

    static String decimalQuotients() {
        return decimalPairs(1) + decimalPairs(2);
    }

    static String decimalOrder() {
        return decimalPairs(3) + new BigDecimal("1E+1000000000").compareTo(new BigDecimal("1E-1000000000"));
    }

    static String decimalRounding() {
        String[] values = {"1.25", "-1.25", "1.35", "-1.35", "1.26", "-1.24", "1.20", "0.05", "-0.05"};
        BigDecimal[] divisors = {new BigDecimal("3"), new BigDecimal("-0.7"), new BigDecimal("1E+2")};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < values.length; i++) {
            BigDecimal v = new BigDecimal(values[i]);
            for (int mode = -1; mode <= 8; mode++) {
                int m = mode;
                add(out, new Fix.Step() {
                    public Object run() {
                        return v.setScale(1, m);
                    }
                });
                for (int d = 0; d < divisors.length; d++) {
                    BigDecimal by = divisors[d];
                    add(out, new Fix.Step() {
                        public Object run() {
                            return v.divide(by, 3, m) + "," + v.divide(by, m);
                        }
                    });
                }
            }
        }
        return out.toString();
    }

    static String decimalFacts() {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < DECIMALS.length; i++) {
            BigDecimal a = new BigDecimal(DECIMALS[i]);
            out.append(Fix.of(a, a.toPlainString(), a.toEngineeringString(), a.scale(), a.precision(), a.unscaledValue(),
                    a.hashCode(), a.negate(), a.abs(), a.stripTrailingZeros(), a.ulp(), a.toBigInteger(), a.intValue(),
                    a.longValue(), a.doubleValue(), a.floatValue(), a.movePointLeft(3), a.movePointRight(3),
                    a.movePointLeft(-1), a.scaleByPowerOfTen(4), a.setScale(12), a.pow(3)));
            for (int n = 0; n < 4; n++) {
                int size = n;
                add(out.append(' '), new Fix.Step() {
                    public Object run() {
                        return size == 0 ? "" + a.byteValueExact() : size == 1 ? "" + a.shortValueExact()
                                : size == 2 ? "" + a.intValueExact() : a.longValueExact() + "," + a.toBigIntegerExact();
                    }
                });
            }
            out.append(';');
        }
        return out.toString();
    }

    static String decimalTexts() {
        String[] texts = {"+1.5", ".5", "-.5", "5.", "-5.e2", "1e5", "1E-5", "", ".", "-", "1.2.3", "1.-2", "-+1", "1e", "1e+-2",
            "1E+2147483648", "e5", " 1", "00.10", "1e2147483647"};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < texts.length; i++) {
            String text = texts[i];
            add(out, new Fix.Step() {
                public Object run() {
                    return new BigDecimal(text);
                }
            });
        }
        double[] doubles = {0, -0.0, 0.1, -1.5, 1e22, 1e-7, 123456789.125, Double.MIN_VALUE, Double.MAX_VALUE, Double.NaN};
        for (int i = 0; i < doubles.length; i++) {
            double d = doubles[i];
            add(out, new Fix.Step() {
                public Object run() {
                    return new BigDecimal(d) + "," + BigDecimal.valueOf(d);
                }
            });
        }
        return out.append(new BigDecimal("x12.5y".toCharArray(), 1, 4)).append(BigDecimal.valueOf(125, 2))
                .append(BigDecimal.TEN).toString();
    }

    static String oversized() {
        BigInteger large = BigInteger.ONE.shiftLeft(30000);
        return Fix.of(large.multiply(large).bitLength(), large.toString().length(), Fix.thrown(new Fix.Step() {
            public Object run() {
                return BigInteger.ONE.shiftLeft(Integer.MAX_VALUE);
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() {
                return BigInteger.TEN.pow(Integer.MAX_VALUE);
            }
        }), BigInteger.ZERO.shiftLeft(Integer.MAX_VALUE), new BigInteger("-1").pow(Integer.MAX_VALUE));
    }
}

package org.dvb.dsmcc;

import java.io.Serializable;

public class NPTRate implements Serializable {
    private final int numerator;
    private final int denominator;

    NPTRate(int numerator, int denominator) {
        this.numerator = numerator;
        this.denominator = denominator;
    }

    public int getNumerator() {
        return numerator;
    }

    public int getDenominator() {
        return denominator;
    }
}

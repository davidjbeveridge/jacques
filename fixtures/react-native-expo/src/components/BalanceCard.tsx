import { StyleSheet, Text, View } from 'react-native';

type BalanceCardProps = {
  balance: string;
  cardColor: string;
  stateDescription: string;
  textColor: string;
};

const styles = StyleSheet.create({
  card: {
    borderRadius: 12,
    gap: 8,
    padding: 16,
  },
  label: {
    fontSize: 14,
  },
  balance: {
    fontSize: 24,
    fontWeight: '700',
  },
});

export function BalanceCard({
  balance,
  cardColor,
  stateDescription,
  textColor,
}: BalanceCardProps) {
  return (
    <View
      accessibilityLabel={stateDescription + ' Available balance ' + balance + '.'}
      accessible
      style={[styles.card, { backgroundColor: cardColor }]}
      testID="jacques-native-balance-card"
    >
      <Text style={[styles.label, { color: textColor }]} testID="jacques-native-balance-label">
        Available balance
      </Text>
      <Text style={[styles.balance, { color: textColor }]} testID="jacques-native-balance-value">
        {balance}
      </Text>
    </View>
  );
}

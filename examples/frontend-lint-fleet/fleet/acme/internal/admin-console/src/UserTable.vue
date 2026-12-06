<script setup>
import { get } from '@acme/http';
import { ref } from 'vue';

const users = ref([]);
get('/admin/users').then((rows) => { users.value = rows; });
</script>

<template>
  <table>
    <tr v-for="user in users" :key="user.id">
      <td>{{ user.name }}</td>
      <td><button @click="$emit('disable', user.id)">Disable</button></td>
    </tr>
  </table>
</template>
